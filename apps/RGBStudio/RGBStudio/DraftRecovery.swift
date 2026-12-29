// SPDX-License-Identifier: MIT
import AppKit
import Foundation

// Only the changed files are copied. Fingerprints tie them to the exact inputs
// they were edited against, including the palette mapping outside the draft.
struct DraftSnapshot: Codable {
  let version: Int
  let date: Date
  let project: UInt64
  let baseline: [String: String]
  let mapping: String?
  let edits: [String: Data]

  enum State { case saved, recoverable, conflict }

  @MainActor func state(in p: Project) -> State {
    guard project == p.identity else { return .conflict }
    if edits.allSatisfy({ p.files[$0.key] == $0.value }) { return .saved }
    guard baseline == p.saved.mapValues(\.fingerprint), mapping == p.draftMapping else {
      return .conflict
    }
    return .recoverable
  }

  @MainActor func restore(into p: Project) throws {
    try ensureStudio(!p.dirty && state(in: p) == .recoverable, "The project has changed.")
    if let bytes = edits[worldFile] { _ = try World.read(bytes) }
    if edits[audioFile] != nil || edits[worldFile] != nil,
      let audio = edits[audioFile] ?? p.files[audioFile],
      let world = edits[worldFile] ?? p.files[worldFile]
    {
      _ = try AudioPipe.check(world, audio)
      _ = try JSONDecoder().decode(AudioBook.self, from: audio)
    }
    if let bytes = edits[spriteSource] { _ = try SpriteBook.read(bytes) }
    if let bytes = edits[metaFile] { _ = try Metasprite.read(bytes) }
    try p.apply(p.change("Restore Draft", edits))
    p.trusted = false
    p.status = "Draft restored · Review your edits before saving"
  }

  @MainActor func comparison(_ p: Project) -> String {
    let diff = ChangeSet(
      title: "Draft", epoch: p.epoch, revision: p.revision, before: p.files,
      after: edits, description: "")
    let onDisk = p.saved.mapValues(\.fingerprint)
    var changed = Set(baseline.keys).union(onDisk.keys).filter { baseline[$0] != onDisk[$0] }
    if p.draftMapping != mapping { changed.insert(GameColors.path) }
    let summary =
      changed.isEmpty
      ? "" : "Changed on disk · " + changed.sorted().joined(separator: ", ") + "\n\n"
    return summary
      + edits.keys.sorted().map { path in
        let old = p.files[path] ?? Data()
        let new = edits[path]!
        let detail: String
        if old == new {
          detail = "Already on disk"
        } else if path.hasSuffix(".bin") || path.hasSuffix(".png") {
          let count = zip(old, new).filter { $0 != $1 }.count + abs(old.count - new.count)
          detail = "\(count) changed bytes · \(old.count) → \(new.count) bytes"
        } else {
          let text = diff.diff(path)
          detail = text.count > 16000 ? String(text.prefix(16000)) + "\n… Preview truncated" : text
        }
        return path + "\n" + detail
      }.joined(separator: "\n\n")
  }
}

private final class DraftStore: Sendable {
  let directory: URL
  private let lock: Int32
  private var current: URL { directory.appendingPathComponent("draft.plist") }

  init(root: URL) throws {
    directory = try PrivateFiles.folder(
      "Drafts/" + Data(root.standardizedFileURL.path.utf8).fingerprint)
    let fd = open(directory.path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
    guard fd >= 0 else { throw StudioError("Cannot open draft storage.") }
    guard flock(fd, LOCK_EX | LOCK_NB) == 0 else {
      close(fd)
      throw StudioError("This project is already open in another Studio window.")
    }
    lock = fd
  }

  deinit { close(lock) }

  func read() throws -> DraftSnapshot? {
    var info = stat()
    if lstat(current.path, &info) != 0 && errno == ENOENT { return nil }
    let file = try SourceFile.read(current.lastPathComponent, in: directory, limit: 32 << 20)
    let snapshot = try PropertyListDecoder().decode(DraftSnapshot.self, from: file.bytes)
    try ensureStudio(
      snapshot.version == 1 && !snapshot.edits.isEmpty
        && snapshot.edits.allSatisfy {
          snapshot.baseline[$0.key] != nil && $0.value.count <= 1_048_576
        },
      "Unrecognized draft format.")
    return snapshot
  }

  func write(_ snapshot: DraftSnapshot) throws {
    let bytes = try PropertyListEncoder().encode(snapshot)
    try ensureStudio(bytes.count <= 32 << 20, "The draft exceeds the recovery storage limit.")
    let stage = directory.appendingPathComponent("next")
    try remove(stage)
    try PrivateFiles.write(bytes, at: stage)
    try ensureStudio(rename(stage.path, current.path) == 0, "Could not replace the recovery copy.")
  }

  private func remove(_ url: URL) throws {
    if unlink(url.path) != 0 && errno != ENOENT {
      throw StudioError("Could not clear the recovery copy.")
    }
  }

  func clear() throws {
    try remove(current)
    try remove(directory.appendingPathComponent("next"))
  }

  // Keep a human-readable copy even when files have been removed from the
  // project. Never use a snapshot path as an output directory.
  func archive(_ snapshot: DraftSnapshot?) throws -> URL {
    let folder = try PrivateFiles.folder("Recovered Drafts/" + UUID().uuidString)
    if let snapshot {
      for (i, path) in snapshot.edits.keys.sorted().enumerated() {
        let name = String(i + 1) + " " + (path as NSString).lastPathComponent
        try PrivateFiles.write(snapshot.edits[path]!, at: folder.appendingPathComponent(name))
      }
    }
    try ensureStudio(
      rename(current.path, folder.appendingPathComponent("draft.plist").path) == 0,
      "Could not move the original draft. It is still in recovery storage.")
    return folder
  }
}

@MainActor final class DraftRecovery {
  private let store: DraftStore
  private let queue = DispatchQueue(label: "org.rgb.studio.drafts", qos: .utility)
  private var timer: Task<Void, Never>?
  private var deadline: ContinuousClock.Instant?

  init(root: URL) throws { store = try DraftStore(root: root) }

  func read() throws -> DraftSnapshot? { try queue.sync { try store.read() } }

  func clear() throws {
    timer?.cancel()
    timer = nil
    deadline = nil
    // Wait for a pending rename before deleting so an older write cannot
    // resurrect a discarded or saved draft.
    try queue.sync { try store.clear() }
  }

  func schedule(_ p: Project, now: ContinuousClock.Instant = .now) {
    timer?.cancel()
    if !p.dirty {
      do {
        try clear()
        p.draftError = nil
      } catch { p.draftError = error.localizedDescription }
      return
    }
    let latest = deadline ?? now.advanced(by: .seconds(30))
    deadline = latest
    if now >= latest {
      checkpoint(p)
      return
    }
    let when = min(latest, now.advanced(by: .seconds(2)))
    timer = Task { [weak self, weak p] in
      do { try await Task.sleep(until: when, clock: .continuous) } catch { return }
      guard !Task.isCancelled, let p else { return }
      self?.checkpoint(p)
    }
  }

  private func checkpoint(_ p: Project) {
    deadline = nil
    let (base, files, identity, mapping, revision) = (
      p.saved, p.files, p.identity, p.draftMapping, p.revision
    )
    queue.async { [weak p, weak self, store] in
      let snapshot = DraftSnapshot(
        version: 1, date: Date(), project: identity,
        baseline: base.mapValues(\.fingerprint), mapping: mapping,
        edits: files.filter { base[$0.key] != $0.value })
      let failure: String?
      do {
        try store.write(snapshot)
        failure = nil
      } catch { failure = error.localizedDescription }
      Task { @MainActor in
        guard let self, let p, p.drafts === self, p.revision == revision else { return }
        p.draftError = failure
        if failure != nil { self.schedule(p) }
      }
    }
  }

  func keepSeparately(_ snapshot: DraftSnapshot?) throws -> URL {
    try queue.sync { try store.archive(snapshot) }
  }
}

extension Project {
  var draftMapping: String? { (try? colorSource?.get())?.mapping.bytes.fingerprint }

  func beginDraftRecovery(
    present: @MainActor (NSAlert) -> NSApplication.ModalResponse = { $0.runModal() }
  )
    throws
  {
    let recovery = try DraftRecovery(root: root)
    let previous: DraftSnapshot?
    do { previous = try recovery.read() } catch {
      let alert = NSAlert()
      alert.messageText = "Studio couldn’t read the recovery copy for \(name)"
      alert.informativeText =
        "Keep the original copy in a separate folder and open the saved project."
      alert.addButton(withTitle: "Keep Copy and Open")
      alert.addButton(withTitle: "Cancel")
      guard present(alert) == .alertFirstButtonReturn else { throw CocoaError(.userCancelled) }
      NSWorkspace.shared.open(try recovery.keepSeparately(nil))
      previous = nil
    }
    if let previous { try offerRecovery(previous, recovery, present) }
    drafts = recovery
  }

  private func offerRecovery(
    _ snapshot: DraftSnapshot, _ recovery: DraftRecovery,
    _ present: @MainActor (NSAlert) -> NSApplication.ModalResponse
  ) throws {
    let state = snapshot.state(in: self)
    if state == .saved {
      try recovery.clear()
      return
    }
    let conflict = state == .conflict
    var comparing = false
    while true {
      let alert = NSAlert()
      alert.messageText =
        conflict ? "The saved project changed" : "Recover unsaved edits to \(name)?"
      alert.informativeText =
        "\(name) · \(snapshot.date.formatted())\n"
        + (conflict
          ? "Keep the draft files in a separate folder and open the current project. Your files on disk will stay unchanged."
          : "Restoring opens the draft for review. The project on disk stays unchanged until you save.")
      if comparing {
        let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 530, height: 280))
        scroll.hasVerticalScroller = true
        let text = NSTextView(frame: scroll.bounds)
        text.isEditable = false
        text.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        text.textContainer?.widthTracksTextView = true
        text.string = "− Saved project    + Recovered draft\n\n" + snapshot.comparison(self)
        scroll.documentView = text
        alert.accessoryView = scroll
      }
      alert.addButton(withTitle: conflict ? "Keep Draft Files Separately" : "Restore Draft")
      alert.addButton(withTitle: comparing ? "Hide Changes" : "Compare Changes")
      alert.addButton(withTitle: "Discard Draft").hasDestructiveAction = true
      alert.addButton(withTitle: "Cancel").keyEquivalent = "\u{1b}"
      switch present(alert) {
      case .alertFirstButtonReturn:
        if conflict {
          NSWorkspace.shared.open(try recovery.keepSeparately(snapshot))
        } else {
          try snapshot.restore(into: self)
        }
        return
      case .alertSecondButtonReturn: comparing.toggle()
      case .alertThirdButtonReturn:
        try recovery.clear()
        return
      default: throw CocoaError(.userCancelled)
      }
    }
  }

  func endDraftRecovery() {
    do { try drafts?.clear() } catch { NSAlert(error: error).runModal() }
    drafts = nil
  }
}
