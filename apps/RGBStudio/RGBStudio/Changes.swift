// SPDX-License-Identifier: MIT
import Foundation
import SwiftUI

struct ChangeSet: Identifiable {
  let id = UUID()
  let title: String
  let epoch: UUID
  let revision: UInt64
  let before: [String: Data]
  let after: [String: Data]
  let description: String
  var art: Int?
  var scope: ProposalScope?
  var paths: [String] { after.keys.filter { before[$0] != after[$0] }.sorted() }
  func diff(_ file: String) -> String {
    guard !file.hasSuffix(".png") && !file.hasSuffix(".bin") else { return description }
    let old = String(decoding: before[file] ?? Data(), as: UTF8.self).components(separatedBy: "\n")
    let new = String(decoding: after[file] ?? Data(), as: UTF8.self).components(separatedBy: "\n")
    let prefix = zip(old, new).prefix(while: ==).count
    let suffix = zip(old.dropFirst(prefix).reversed(), new.dropFirst(prefix).reversed()).prefix(
      while: ==
    ).count
    return
      (old.dropFirst(prefix).dropLast(suffix).map { "− " + $0 }
      + new.dropFirst(prefix).dropLast(suffix).map { "+ " + $0 }).joined(separator: "\n")
  }
}

extension Project {
  func verifyDisk() throws {
    var st = stat()
    try ensureStudio(
      lstat(root.path, &st) == 0 && st.st_ino == identity && st.st_mode & S_IFMT == S_IFDIR)
    for (path, expected) in original {
      let f = try SourceFile.read(path, in: root)
      try ensureStudio(
        expected == f, "\(path) changed outside Studio. Review the new version first.")
    }
  }
  func change(_ title: String, _ data: [String: Data], details: String = "") throws -> ChangeSet {
    try ensureStudio(
      !data.isEmpty && data.keys.allSatisfy { files[$0] != nil || $0 == settingsFile })
    var after = files
    for (path, bytes) in data {
      try ensureStudio(bytes.count <= 1_048_576, "File exceeds the editable size limit.")
      after[path] = bytes
    }
    try ensureStudio(files != after, "No change to apply.")
    return ChangeSet(
      title: title, epoch: epoch, revision: revision, before: files, after: after,
      description: details)
  }
  func apply(_ proposed: ChangeSet, reviewed: Bool = true) throws {
    try ensureStudio(
      proposed.epoch == epoch && proposed.revision == revision && proposed.before == files)
    if let guardSelection = proposed.scope { try guardSelection.validate(self) }
    if reviewed { try verifyDisk() }
    if proposed.paths.contains(where: { $0.hasSuffix(".rs") }) { trusted = false }
    undos.append(proposed)
    if undos.count > 128 { undos.removeFirst() }
    redos.removeAll()
    files = proposed.after
    normalizeArt(proposed)
    revision &+= 1
    if linked { syncSelection() }
    pending = nil
    status = "\(proposed.title) · Applied to draft"
  }
  func undo(_ forward: Bool = false) {
    handle {
      guard let change = forward ? redos.last : undos.last else { return }
      try ensureStudio(files == (forward ? change.before : change.after))
      if forward { try verifyDisk() }
      if forward {
        redos.removeLast()
        undos.append(change)
      } else {
        undos.removeLast()
        redos.append(change)
      }
      if change.paths.contains(where: { $0.hasSuffix(".rs") }) { trusted = false }
      files = forward ? change.after : change.before
      normalizeArt(change)
      revision &+= 1
      if linked { syncSelection() }
      pending = nil
      status = (forward ? "Redid " : "Undid ") + change.title
    }
  }
  func save() throws {
    try ensureStudio(!busy, "Wait for the active command to finish before saving.")
    guard dirty else { return }
    if original[GameColors.file]?.bytes != files[GameColors.file],
      let game = try? colorSource?.get()
    {
      let current = try SourceFile.read(GameColors.path, in: root, limit: 32768)
      try ensureStudio(
        current == game.mapping,
        "The palette mapping changed outside Studio. Reopen the project before recoloring.")
    }
    var writing = files
    if original[spriteSource] == nil && writing[spriteSource] == SpriteBook.empty {
      writing.removeValue(forKey: spriteSource)
    }
    try SaveTransaction(root: root, identity: identity).save(original: original, files: writing)
    var new = [String: SourceFile]()
    for (path, bytes) in writing {
      let f = try SourceFile.read(path, in: root)
      try ensureStudio(f.bytes == bytes, "Saved file changed externally. Draft retained.")
      new[path] = f
    }
    original = new
    revision &+= 1
    status = "Saved \(name)"
  }
  func propose() {
    handle {
      let path = source
      let value = text(path)
      let lines = value.components(separatedBy: "\n")
      let shared = path == rulesFile && hasRules
      let fallback = shared ? primaryRule.link.anchor : "fn drone("
      let anchor = selectedLink.flatMap { $0.file == path ? $0.anchor : nil } ?? fallback
      let area: Range<Int>
      if shared {
        area = try ruleRange(lines, anchor: anchor)
      } else if let n = lines.firstIndex(where: { $0.contains(anchor) }) {
        var end = n + 1
        if anchor == "let writes = [" {
          guard let line = lines[n...].firstIndex(where: { $0.contains("let count = ") }) else {
            throw StudioError("Select a matching display routine.")
          }
          area = line..<(line + 1)
        } else {
          if lines[n].contains("fn ") {
            let indent = lines[n].prefix(while: { $0.isWhitespace })
            guard let close = lines[(n + 1)...].firstIndex(where: { $0 == indent + "}" }) else {
              throw StudioError("Choose a complete function.")
            }
            end = close + 1
          }
          area = n..<end
        }
      } else {
        throw StudioError("Choose a Rust function in the inspector first.")
      }
      let selected = lines[area].joined(separator: "\n")
      let rev = revision
      let selectionScope = ProposalScope(selection: nav.selected, locked: false, source: path)
      let symbol = selectedLink?.symbol
      var facts = "Selected source:\n" + selected
      var attachments = [
        "Surrounding code": lines[
          max(0, area.lowerBound - 8)..<min(lines.count, area.upperBound + 8)
        ].joined(separator: "\n")
      ]
      let image = shared ? nil : captured?.capture.png
      var scope = ""
      if shared {
        let uses =
          world?.rooms.reduce(0) { total, room in
            total + (room.objects ?? []).filter { $0.kind != "enemy" }.count
          } ?? 0
        scope = "Shared Rust can affect \(uses) placements across all rooms."
        attachments["Rule API"] = RuleFunction.guide
        let placement = ruleSelection
        facts = [scope, placement?.context, facts].compactMap { $0 }.joined(separator: "\n")
        if let placement {
          attachments["Selected object fields"] = try placement.fields.json()
        }
      }
      let kind = shared ? "Shared rule" : "Rust"
      let review = ["Lines \(area.lowerBound+1)–\(area.upperBound)", scope].filter { !$0.isEmpty }
        .joined(separator: " · ")
      var e = Evidence(
        title: "\(kind) · \(path) · lines \(area.lowerBound+1)–\(area.upperBound)",
        facts: facts, attachments: attachments, image: image)
      if shared { e = withRuleCapture(e, for: ruleSelection) }
      e.change =
        "Only these selected lines in \(path). Return literal replacement Rust, without markdown or commentary."
        + (shared
          ? " Return the complete named function in rustfmt style, with no other items." : "")
      e.receive = { [weak self] response in
        guard let self else { return }
        try ensureStudio(
          rev == revision && !response.contains("~~~") && !response.contains("\u{60}\u{60}\u{60}")
            && !response.contains("\0"))
        if linked {
          try selectionScope.validate(self)
          try ensureStudio(
            selectedLink?.symbol == symbol && (try? ruleRange(lines, anchor: anchor)) != nil,
            "Choose a verified Rust handler first.")
        }
        let replacement = shared ? response.trimmingCharacters(in: .newlines) : response
        if shared || linked {
          let declaration = lines[area.lowerBound]
          guard let fn = declaration.range(of: "fn "),
            let args = declaration[fn.upperBound...].firstIndex(of: "(")
          else { throw StudioError("Select a named rule function.") }
          let name = String(declaration[fn.lowerBound...args])
          let proposed = replacement.components(separatedBy: "\n")
          try ensureStudio(
            try ruleRange(proposed, anchor: name) == proposed.indices,
            "Return only the selected function. Review wider edits in the Rust editor.")
        }
        var next = lines
        next.replaceSubrange(area, with: [replacement])
        pending = try change(
          "Edit \(kind)", [path: Data(next.joined(separator: "\n").utf8)], details: review)
        if linked { pending?.scope = selectionScope }
      }
      evidence = withBudget(e)
    }
  }
}

struct ReviewPane: View {
  @ObservedObject var project: Project
  let change: ChangeSet
  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Text(change.title).font(.title2.bold())
      ScrollView {
        Text(change.description).frame(maxWidth: .infinity, alignment: .leading).textSelection(
          .enabled)
      }.frame(maxHeight: 90)
      if let tile = change.art, let old = try? project.pixels(tile, data: change.before),
        let new = try? project.pixels(tile, data: change.after)
      {
        let ink = project.picture != nil ? Ink.monochrome : project.ink(tile)
        HStack {
          SpriteImage(colors: old, columns: project.artWidth, ink: ink).frame(width: 96, height: 96)
            .accessibilityLabel("Before")
          if project.metasprite == nil, [36, 37].contains(tile),
            let adjacent = try? project.pixels(73 - tile, data: change.after)
          {
            TimelineView(.animation(minimumInterval: 1.0 / 15)) { t in
              let phase = Int(t.date.timeIntervalSinceReferenceDate * 60) / 8 % 2
              SpriteImage(
                colors: phase == 0 ? new : adjacent, ink: project.ink(phase == 0 ? tile : 73 - tile)
              ).frame(width: 72, height: 72)
                .accessibilityLabel("Animated preview with the other shared frame")
            }
          }
          Image(systemName: "arrow.right")
          SpriteImage(colors: new, columns: project.artWidth, ink: ink).frame(width: 96, height: 96)
            .accessibilityLabel("After")
        }
        let coords = old.indices.filter { new.indices.contains($0) && old[$0] != new[$0] }.map {
          "(\($0%project.artWidth),\($0/project.artWidth)) \(old[$0]) → \(new[$0])"
        }
        Text(coords.joined(separator: ", ") + ". All other pixels unchanged.").font(.caption)
          .textSelection(.enabled)
      }
      ScrollView {
        VStack(alignment: .leading) {
          ForEach(change.paths, id: \.self) { name in
            Text(name).font(.headline)
            Text(verbatim: change.diff(name)).textSelection(.enabled).font(.body.monospaced())
          }
        }.frame(maxWidth: .infinity, alignment: .leading)
      }
      if let result = project.comparison, result.proposal == change.id {
        HStack {
          ForEach([result.before, result.after].indices, id: \.self) { index in
            if let data = [result.before, result.after][index], let picture = NSImage(data: data) {
              Image(nsImage: picture).interpolation(.none).resizable().frame(
                width: 160, height: 144
              ).accessibilityLabel(index == 0 ? "Before the repair" : "After the repair")
            }
          }
          if result.passed { Button("Save Regression…") { project.saveRegression(result) } }
        }
        Text(result.budget).font(.caption.monospacedDigit()).textSelection(.enabled)
      }
      Text(project.status).foregroundStyle(.secondary).lineLimit(3)
      HStack {
        Button("Discard") { project.pending = nil }
        Spacer()
        if project.inspection {
          Button("Try") { project.preview(change) }.disabled(project.busy)
        }
        Button("Apply to Draft") { project.handle { try project.apply(change) } }.buttonStyle(
          .borderedProminent
        ).disabled(project.busy)
      }
    }.padding(24).frame(width: 650, height: project.comparison == nil ? 500 : 630)
  }
}
