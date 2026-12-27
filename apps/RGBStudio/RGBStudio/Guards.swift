// SPDX-License-Identifier: MIT
import SwiftUI

let guardFile = "assets/guards.txt"

struct GuardRules {
  var values: [Int]
  init(_ data: Data) throws {
    values = String(decoding: data, as: UTF8.self).compactMap(\.wholeNumberValue)
    try ensureStudio(
      data.count == 10 && data.last == 10 && values.count == 9 && (1...4).contains(values[0])
        && values[1...4].allSatisfy { (0...4).contains($0) }
        && values[5...8].allSatisfy { (0...1).contains($0) }, "Invalid guard property data.")
  }
  var data: Data { Data((values.map(String.init).joined() + "\n").utf8) }
  var speeds: [Int] { values[1...4].map { $0 == 0 ? values[0] : $0 } }
  func linked(_ selection: Set<Int>) throws -> Self {
    try ensureStudio(
      selection.count == 3 && selection.allSatisfy { (0..<4).contains($0) },
      "Choose three guards and the chest.")
    var copy = self
    for i in 0..<4 { copy.values[i + 5] = selection.contains(i) ? 1 : 0 }
    return copy
  }
}

// Only restore exact omissions from the bundled starter. A custom function
// cannot be recognized safely from an event name or a comment alone.
struct GuardDependencies {
  static let path = "src/game.rs"
  let missing: [String]
  let restored: Data

  init(_ source: String) throws {
    guard let url = Bundle.main.url(forResource: "guard-template", withExtension: "rs"),
      let template = try? String(contentsOf: url, encoding: .utf8)
    else { throw StudioError("Rebuild Studio to restore the guard event template.") }
    func region(_ start: String, _ end: String) throws -> String {
      guard let a = template.range(of: start),
        let b = template.range(of: end, range: a.upperBound..<template.endIndex)
      else { throw StudioError("The installed guard template is incompatible.") }
      return String(template[a.lowerBound..<b.lowerBound])
    }
    let events = try region("    fn defeat(", "    pub fn draw(")
    let handler = try region("    fn defeat(", "    pub fn step(")
    let audio = try region("            screen.play(Effect {", "        }\n    }\n    pub fn step(")
    let count = "            self.sounds += 1;\n"
    let call = "                self.defeat(id, screen);\n"
    guard source.components(separatedBy: "fn step(").count == 2,
      source.components(separatedBy: "fn defeat(").count <= 2
    else {
      throw StudioError("Open the customized guard handlers in Rust before linking.")
    }
    for (omitted, dependency) in [
      ("", ""), (count + audio, "sound and counter"), (audio, "sound"),
      (count, "sound counter"), (handler, "defeat event and sound"),
    ] {
      let base = omitted.isEmpty ? events : events.replacingOccurrences(of: omitted, with: "")
      for lacksCaller in [false, true] {
        let variant = lacksCaller ? base.replacingOccurrences(of: call, with: "") : base
        guard let span = source.range(of: variant),
          source.components(separatedBy: variant).count == 2,
          omitted != handler || !source.contains("fn defeat(")
        else { continue }
        missing = [dependency, lacksCaller ? "defeat notification" : ""].filter { !$0.isEmpty }
        restored = Data(source.replacingCharacters(in: span, with: events).utf8)
        return
      }
    }
    throw StudioError(
      "Custom guard handler. Review Room::step and Room::defeat in Rust before linking.")
  }
}

extension Project {
  func guardChange(_ selection: Set<Int>, allowRepair: Bool) throws -> ChangeSet {
    guard let data = files[guardFile] else { throw StudioError("Missing guard properties.") }
    let properties = try GuardRules(data).linked(selection)
    let dependencies = try GuardDependencies(text(GuardDependencies.path))
    let names = selection.sorted().map { ["A", "B", "C", "D"][$0] }.joined(separator: ", ")
    var changes = [guardFile: properties.data]
    var details =
      "Guards \(names) → Chest. Room::step reports each defeat to Room::defeat. The last selected defeat unlocks the chest and plays one sound. Speeds stay unchanged."
    if !dependencies.missing.isEmpty {
      let extra = "Restore " + dependencies.missing.joined(separator: ", ") + " in src/game.rs."
      try ensureStudio(allowRepair, "Additional scope required. " + extra)
      changes[GuardDependencies.path] = dependencies.restored
      details += "\n" + extra
    }
    return try change("Connect guards to chest", changes, details: details)
  }
}

struct GuardInspector: View {
  @ObservedObject var project: Project
  let rules: GuardRules
  let labels = ["A", "B", "C", "D"]
  @State private var group = Set<Int>()
  @State private var chest = false
  @State private var pin: String?
  @State private var repairRevision: UInt64?
  private var dependencies: Result<GuardDependencies, Error> {
    Result { try GuardDependencies(project.text(GuardDependencies.path)) }
  }
  private var scopeReady: Bool {
    guard case .success(let plan) = dependencies else { return false }
    return plan.missing.isEmpty || repairRevision == project.revision
  }
  func set(_ ids: [Int], _ value: Int) {
    project.handle {
      var updated = rules
      for i in ids { updated.values[i] = value }
      _ = try GuardRules(updated.data)
      try project.apply(project.change("Change guard speeds", [guardFile: updated.data]))
    }
  }
  func link(_ ask: Bool) {
    project.handle {
      let selected = group
      let names = selected.sorted().map { labels[$0] }.joined(separator: ", ")
      let change = try project.guardChange(
        selected, allowRepair: repairRevision == project.revision)
      if ask {
        var e = Evidence(title: "Guards \(names) → Chest", facts: change.description)
        for path in change.paths { e.attachments[path] = change.diff(path) }
        e.change =
          "Return LINK for exactly this change to \(change.paths.joined(separator:", ")). If another resource is needed, describe it instead."
        e.receive = { [weak project] response in
          try ensureStudio(
            response.trimmingCharacters(in: .whitespacesAndNewlines) == "LINK",
            "Additional resources require another review.")
          try ensureStudio(project?.revision == change.revision)
          project?.pending = change
        }
        project.evidence = project.withBudget(e)
      } else {
        project.pending = change
      }
    }
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Text("Guard properties").font(.headline)
      Stepper(
        "Default speed \(rules.values[0])",
        value: Binding(get: { rules.values[0] }, set: { set([0], $0) }), in: 1...4)
      ForEach(0..<4, id: \.self) { i in
        Toggle(
          "\(labels[i]) · \(rules.speeds[i]) \(rules.values[i+1]==0 ? "inherited":"override")",
          isOn: Binding(
            get: { group.contains(i) },
            set: { on in
              if on { group.insert(i) } else { group.remove(i) }
            }))
      }
      if !group.isEmpty {
        let common = Set(group.map { rules.speeds[$0] })
        Text(common.count == 1 ? "Speed \(common.first ?? 0)" : "Speed · Mixed")
        HStack {
          ForEach(1...4, id: \.self) { n in Button(String(n)) { set(group.map { $0 + 1 }, n) } }
          Button("Reset") { set(group.map { $0 + 1 }, 0) }
        }
        Button("Pin Speeds") {
          pin = group.sorted().map { "\(labels[$0]) · \(rules.speeds[$0])" }.joined(
            separator: "   ")
        }
      }
      if let pin { Label(pin, systemImage: "pin") }
      Toggle("Chest", isOn: $chest)
      if group.count == 3 && chest {
        Text("Selected guards report defeats. The chest receives the unlock and plays one sound.")
        switch dependencies {
        case .success(let plan):
          if !plan.missing.isEmpty {
            Text("Missing " + plan.missing.joined(separator: ", ")).foregroundStyle(.orange)
            Toggle(
              "Include the missing Rust code from the installed guards template",
              isOn: Binding(
                get: { repairRevision == project.revision },
                set: { repairRevision = $0 ? project.revision : nil }))
          }
        case .failure(let error): Text(error.localizedDescription).foregroundStyle(.orange)
        }
      }
      HStack {
        Button("Link") { link(false) }
        Button("Ask Codex…") { link(true) }
      }.disabled(group.count != 3 || !chest || !scopeReady)
        .onChange(of: group) { repairRevision = nil }
        .onChange(of: chest) { repairRevision = nil }
      Text("Events").bold()
      ForEach(["new", "step", "defeat", "draw", "speed"], id: \.self) { event in
        let usage = [
          "new": "Create · Game startup and Start", "step": "Update · Game loop",
          "defeat": "Interact · Room::step → chest and sound", "draw": "Render · Game loop",
          "speed": "Property · Room::draw → guards A–D",
        ]
        Text(usage[event] ?? "").font(.caption)
        Button("Room::\(event)") {
          project.source = "src/game.rs"
          project.selectedLink = SourceLink(
            file: project.source, symbol: "Room::" + event, anchor: "fn " + event + "(")
          project.section = .code
        }.buttonStyle(.link).disabled(
          !project.text(GuardDependencies.path).contains("fn " + event + "("))
      }
    }
  }
}
