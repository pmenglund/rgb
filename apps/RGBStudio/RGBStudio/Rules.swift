// SPDX-License-Identifier: MIT
import SwiftUI

// Stable links into the authored module. The SDK and the binary adapter are
// separate from these functions and never part of a placement replacement.
enum RuleFunction: String, CaseIterable {
  case requirement, interaction

  static func primary(for kind: String) -> RuleFunction {
    kind == "door" ? .requirement : .interaction
  }

  // Pocket hands off the last link when the player does not pick a symbol.
  static func links(for kind: String) -> [SourceLink] {
    let preferred = primary(for: kind)
    return (allCases.filter { $0 != preferred } + [preferred]).map(\.link)
  }

  static let guide = """
    relay-rules starter API. RoomId(u8) is a stable save ID. Flags(u8) is a lamp mask.
    all_on(mask).and(all_off(other)).allows(before) tests the pre-interaction flags.
    grant(flags), toggle(flags), enter(destination) and Change::Finish select one change.
    change.flags_after(before) predicts the result. Page(0) means no dialogue.
    Change door conditions in requirement so drawing and A agree. Use the project's signatures.
    When requirement takes a RoomId, match both permanent IDs. For example, from 8 to 9:
    room == RoomId(8) && matches!(actor.role, Role::Door(_, RoomId(9)))
    Rename _room to room when using it. Keep the supplied gate in interaction.
    Earlier starters use on(Interact).when(requirement(actor)) to construct the gate.
    gate.then(change.say(page).play(effect)).otherwise(say(page).silent())
    """

  var link: SourceLink {
    SourceLink(file: rulesFile, symbol: "rules::" + rawValue, anchor: "fn " + rawValue + "(")
  }
}

struct RuleFields: Codable, Equatable {
  var need, give: UInt8
  var target, text, locked: String

  init?(_ actor: Level.Actor) {
    guard ["door", "switch", "pickup", "npc", "beacon"].contains(actor.kind),
      let need = actor.need, let give = actor.give, let text = actor.text, let locked = actor.locked
    else { return nil }
    self.need = need
    self.give = give
    self.text = text
    self.locked = locked
    target = actor.target
  }

  func json() throws -> String {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    return String(decoding: try encoder.encode(self), as: UTF8.self)
  }

  static func name(_ kind: String) -> String {
    kind == "npc" ? "Keeper" : kind.capitalized
  }

  static func lamps(_ mask: UInt8) -> String {
    let numbers = (0..<8).filter { mask & (1 << $0) != 0 }.map { String($0 + 1) }
    return numbers.isEmpty ? "none" : numbers.joined(separator: ", ")
  }

  static func effect(_ kind: String) -> String {
    switch kind {
    case "door", "beacon": return "Must be off"
    case "switch": return "Toggle"
    default: return "Grant"
    }
  }

  func summary(_ kind: String) -> String {
    var result = "Must be on: \(Self.lamps(need)) · \(Self.effect(kind)): \(Self.lamps(give))"
    if kind == "door" { result += " · Enter \(target)" }
    if kind == "beacon" { result += " · Finish game" }
    return result
  }
}

struct RuleSelection: Identifiable {
  let id = UUID()
  let epoch: UUID
  let revision: UInt64
  let room, slot, roomID: Int
  let roomName: String
  let targetID: Int?
  let actor: Level.Actor
  let fields: RuleFields
  var title: String {
    let name = RuleFields.name(actor.kind)
    return "\(roomName) · \(name) (\(actor.x), \(actor.y))"
  }
  var route: String? {
    guard let targetID else { return nil }
    return "\(roomName) (ID \(roomID)) → \(actor.target) (ID \(targetID))"
  }
  var context: String {
    let destination = targetID.map { ", target room ID \($0)" } ?? ""
    return
      "\(title), room ID \(roomID)\(destination), object \(slot + 1). Lamp 1 is bit 0. need = \(fields.need), give = \(fields.give). \(fields.summary(actor.kind))."
  }
}

extension Project {
  var hasRules: Bool {
    files[worldFile] != nil && files[rulesFile] != nil && files[interactionFile] != nil
  }
  var ruleSelection: RuleSelection? {
    guard hasRules, let level, let actor, let fields = RuleFields(actor) else { return nil }
    var targetID: Int?
    if actor.kind == "door", let rooms = world?.rooms {
      let matches = rooms.indices.filter { rooms[$0].name == actor.target }
      if matches.count == 1, let i = matches.first { targetID = rooms[i].id ?? i }
    }
    return RuleSelection(
      epoch: epoch, revision: revision, room: room, slot: slot, roomID: level.id ?? room,
      roomName: level.name ?? "Room", targetID: targetID, actor: actor, fields: fields)
  }

  func withRuleCapture(_ packet: Evidence, for selection: RuleSelection?) -> Evidence {
    guard let selection, let captured, let id = captured.liveID,
      captured.selection == "placement.\(selection.roomID).\(selection.slot)",
      !dirty, launches[id] == captured.revision,
      let current = try? BuildInputs(root), let index = try? current.liveIndex(),
      index.fingerprint == captured.revision
    else { return packet }
    let state = captured.capture.state
    guard state.field("game.room_id")?.value == selection.roomID,
      let power = state.field("game.power").flatMap({ UInt8(exactly: $0.value) }),
      let dialogue = state.field("game.dialogue")?.value
    else { return packet }
    var packet = packet
    packet.image = captured.capture.png
    packet.attachments["Pocket state"] =
      "Frame \(state.frame) · game.power = \(power) · Lamps on: \(RuleFields.lamps(power)) · game.dialogue = \(dialogue)"
    return packet
  }

  func interactionChange(_ selection: RuleSelection, fields: String) throws -> ChangeSet {
    guard selection.epoch == epoch, selection.revision == revision, let data = files[worldFile]
    else {
      throw StudioError("This placement changed. Select it again.")
    }
    try ensureStudio(!settings.actorsLocked, "Unlock actors first.")
    if linked {
      try ensureStudio(
        selection.actor.id == selectedUse?.id, "Select the requested instance again.")
    }
    let output = try Author.run(
      data, "interaction",
      [
        "room": selection.room, "slot": selection.slot, "fields": fields,
        "id": selection.actor.id as Any? ?? NSNull(),
      ]
    ).0
    let world = try World.read(output)
    guard world.rooms.indices.contains(selection.room),
      let actors = world.rooms[selection.room].objects, actors.indices.contains(selection.slot)
    else { throw StudioError("This placement is no longer present.") }
    let obj = actors[selection.slot]
    guard let next = RuleFields(obj), next != selection.fields
    else { throw StudioError("No change to the selected object.") }
    var result = try change(
      "Edit " + selection.title, [worldFile: output],
      details:
        "Only object \(selection.slot + 1) in \(selection.roomName). Shared Rust stays unchanged.\n"
        + next.summary(obj.kind)
        + (next.text != selection.fields.text ? "\nSuccess: " + next.text : "")
        + (next.locked != selection.fields.locked ? "\nLocked: " + next.locked : ""))
    if linked { result.scope = ProposalScope(selection: nav.selected, locked: true) }
    return result
  }

  func askInteraction(_ selection: RuleSelection) {
    handle {
      try ensureStudio(selection.epoch == epoch && selection.revision == revision)
      var packet = Evidence(
        title: selection.title + " · This placement only",
        facts: selection.context + "\nCurrent fields: " + (try selection.fields.json()))
      let lines = text(rulesFile).components(separatedBy: "\n")
      for function in RuleFunction.allCases {
        if let range = try? ruleRange(lines, anchor: function.link.anchor) {
          packet.attachments[function.link.symbol] = lines[range].joined(separator: "\n")
        }
      }
      if selection.actor.kind == "door" {
        packet.attachments["Destinations"] = world?.rooms.compactMap(\.name).joined(separator: ", ")
      }
      packet.change = """
        Return one JSON object with exactly the current five keys. need and give are integer masks 0–255. \
        give means \(RuleFields.effect(selection.actor.kind)). Preserve target unless changing a door destination. \
        Dialogue uses uppercase A–Z, space or .!?-: and | between pages of up to 32 characters. \
        Keep unchanged fields. No source, position or other placement edits.
        """
      packet.receive = { [weak self] response in
        guard let self else { return }
        pending = try interactionChange(selection, fields: response)
      }
      evidence = withBudget(withRuleCapture(packet, for: selection))
    }
  }

  var primaryRule: RuleFunction { RuleFunction.primary(for: actor?.kind ?? "") }

  func showRule(_ choice: RuleFunction? = nil) {
    let function = choice ?? primaryRule
    section = .code
    source = rulesFile
    selectedLink = function.link
    status = "Shared Rust rule · \(function.rawValue)"
  }
}

struct RuleInspector: View {
  @ObservedObject var project: Project
  let selection: RuleSelection
  @State private var editing: RuleSelection?
  @State private var proposal: ChangeSet?

  private func finishEditing() {
    if let proposal { project.pending = proposal }
    proposal = nil
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Interaction settings").font(.headline)
      Text(selection.fields.summary(selection.actor.kind)).font(.callout)
      Button("Edit This Object…") { editing = selection }
      Button(selection.actor.kind == "door" ? "Open Door Requirement" : "Open Interaction") {
        project.showRule()
      }
      .help("Open the shared Rust function for this object.")
      GroupBox("Ask Codex") {
        VStack(alignment: .leading, spacing: 6) {
          Button("This Placement Only…") { project.askInteraction(selection) }
            .accessibilityLabel("Ask Codex about this placement only")
          ForEach(RuleFunction.allCases, id: \.self) { function in
            Button("Shared " + function.rawValue.capitalized + "…") {
              project.showRule(function)
              project.propose()
            }
            .accessibilityLabel("Ask Codex about shared \(function.rawValue)")
          }
        }.frame(maxWidth: .infinity, alignment: .leading)
      }
      Divider()
      Text("Shared Rust rules").font(.headline)
      ForEach(RuleFunction.allCases, id: \.self) { function in
        Button(function.link.symbol) { project.showRule(function) }
          .buttonStyle(.link)
      }
      Text("Editing these functions can affect interactions in every room.").font(.caption)
    }
    .sheet(item: $editing, onDismiss: finishEditing) { original in
      RuleEditor(project: project, selection: original) { proposal = $0 }
    }
  }
}

private struct RuleEditor: View {
  @ObservedObject var project: Project
  let selection: RuleSelection
  let review: (ChangeSet) -> Void
  @State private var fields: RuleFields
  @State private var problem = ""
  @Environment(\.dismiss) private var dismiss

  init(project: Project, selection: RuleSelection, review: @escaping (ChangeSet) -> Void) {
    self.project = project
    self.selection = selection
    self.review = review
    _fields = State(initialValue: selection.fields)
  }

  private func lamps(_ title: String, _ mask: Binding<UInt8>) -> some View {
    HStack {
      Text(title).frame(width: 108, alignment: .leading)
      ForEach(0..<8, id: \.self) { index in
        let bit: UInt8 = 1 << index
        Toggle(
          String(index + 1),
          isOn: Binding(
            get: { mask.wrappedValue & bit != 0 },
            set: { value in
              if value { mask.wrappedValue |= bit } else { mask.wrappedValue &= ~bit }
            })
        )
        .toggleStyle(.button)
        .accessibilityLabel("\(title), lamp \(index + 1)")
      }
    }
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Text(selection.title).font(.title2.bold())
      Text("Lamps").font(.headline)
      lamps("Must be on", $fields.need)
      lamps(RuleFields.effect(selection.actor.kind), $fields.give)
      if selection.actor.kind == "door", let world = project.world {
        Picker("Destination", selection: $fields.target) {
          ForEach(world.rooms.compactMap(\.name), id: \.self) { name in Text(name).tag(name) }
        }
      }
      Text("Dialogue").font(.headline)
      LabeledContent("Success") {
        TextField("Optional", text: $fields.text).accessibilityLabel("Success dialogue")
      }
      LabeledContent("Locked") {
        TextField("Optional", text: $fields.locked).accessibilityLabel("Locked dialogue")
      }
      Text("Use A–Z, spaces or .!?-: and up to 32 characters per page. Separate pages with |.")
        .font(.caption).foregroundStyle(.secondary)
      if !problem.isEmpty { Text(problem).foregroundStyle(.red).textSelection(.enabled) }
      HStack {
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button("Review Changes") {
          do {
            review(try project.interactionChange(selection, fields: fields.json()))
            dismiss()
          } catch { problem = error.localizedDescription }
        }.disabled(fields == selection.fields).keyboardShortcut(.defaultAction)
      }
    }.padding(22).frame(width: 530).onChange(of: fields) { problem = "" }
  }
}

// The CLI reports a gameplay mismatch as structured data with exit status 1.
// A build error, cancelled run or unsupported CLI never produces a result.
struct RuleReport: Decodable {
  static let arguments = ["test", "--rules", "--json"]
  static let file = "tests/rules/expectations.json"

  struct Placement: Decodable {
    let room, slot, x, y: Int
    let target: Int?
    let kind: String?
    let interaction: Bool?
    let instance, definition: String?
  }
  let version: Int
  let passed: Bool
  let doors, checks: Int?
  let expectations, observations: Int?
  let message: String
  let door, expectation: Placement?
  var isKeeper: Bool { expectation?.kind == "keeper" }
  var isInteraction: Bool { expectation?.interaction == true }

  func placement(in world: World) throws -> (room: Int, slot: Int) {
    guard let item = expectation ?? door,
      let index = world.rooms.indices.first(where: { (world.rooms[$0].id ?? $0) == item.room }),
      let actors = world.rooms[index].objects, actors.indices.contains(item.slot)
    else { throw StudioError("Placement no longer exists. Test rules again.") }
    let actor = actors[item.slot]
    if world.version == 3 {
      try ensureStudio(
        actor.id == item.instance && actor.definition == item.definition,
        "Rebuild with a current RGB CLI to identify this placement.")
    }
    try ensureStudio(
      actor.kind == (isKeeper ? "npc" : "door") && actor.x == item.x && actor.y == item.y,
      "Placement changed. Test rules again.")
    if !isKeeper {
      guard let id = item.target,
        let target = world.rooms.indices.first(where: { (world.rooms[$0].id ?? $0) == id }),
        actor.target == world.rooms[target].name
      else { throw StudioError("Door changed. Test rules again.") }
    }
    return (index, item.slot)
  }

  static func decode(_ data: Data) -> RuleReport? {
    guard let result = try? JSONDecoder().decode(RuleReport.self, from: data),
      !result.message.isEmpty,
      result.passed == (result.door == nil && result.expectation == nil)
    else { return nil }
    if result.version == 1 && result.expectation == nil { return result }
    guard result.version == 2, result.door == nil else { return nil }
    if let issue = result.expectation {
      guard issue.interaction != nil,
        issue.kind == "door" || (result.isKeeper && result.isInteraction && issue.target == nil)
      else { return nil }
    }
    return result
  }

  func sourceLabel(hasRules: Bool) -> String {
    if isInteraction { return hasRules ? "Open Interaction" : "Open interact()" }
    return hasRules ? "Open Requirement" : "Open powered()"
  }
}

extension Project {
  var canTestRules: Bool { files[worldFile] != nil && files[interactionFile] != nil }

  func acceptRules(_ data: Data, inputs: String, submitted: UInt64, suite: Data? = nil) throws {
    try ensureStudio(submitted == revision && !dirty, "Draft changed. Test rules again.")
    guard let world, let report = RuleReport.decode(data)
    else { throw StudioError("Unsupported rule report. Check the RGB version.") }
    if report.passed {
      if let suite {
        guard report.version == 2,
          let doc = try? JSONSerialization.jsonObject(with: suite) as? [String: Any],
          let cases = doc["cases"] as? [[String: Any]], !cases.isEmpty,
          report.expectations == cases.count,
          report.observations
            == cases.reduce(
              0,
              { total, item in
                let expected = item["expect"] as? [String: Any]
                return total + (expected?["kind"] as? String == "door" ? 512 : 1)
              })
        else {
          throw StudioError(
            "Incomplete rule checks. Choose the current RGB command in Game → Configure Tools.")
        }
      } else {
        try ensureStudio(report.version == 1, "Unexpected rule cases. Test rules again.")
      }
      let count = world.rooms.reduce(0) { total, room in
        total + (room.objects ?? []).filter { $0.kind == "door" }.count
      }
      try ensureStudio(
        count > 0 && report.doors == count && report.checks == count * 512,
        "Incomplete door checks. Check the RGB version.")
    } else {
      _ = try report.placement(in: world)
    }
    ruleResult = (report, inputs)
    buildLog = report.message
    status = report.passed ? report.message : "Rule mismatch · " + report.message
  }

  func followRuleFailure(source openSource: Bool) throws {
    guard let result = ruleResult, let world else { throw StudioError("Test rules again.") }
    guard !dirty, (try? BuildInputs(root).digest) == result.inputs else {
      ruleResult = nil
      throw StudioError("Project changed. Test rules again.")
    }
    let placement = try result.report.placement(in: world)
    room = placement.room
    slot = placement.slot
    if let id = actor?.id {
      reveal("instance:" + id)
      nav.mode = .room
    }
    if let actor { cell = actor.y * (level?.columns ?? 20) + actor.x }
    if !openSource {
      section = .room
    } else if hasRules {
      showRule(result.report.isInteraction ? .interaction : .requirement)
    } else {
      section = .code
      source = interactionFile
      let function = result.report.isInteraction ? "interact" : "powered"
      selectedLink = SourceLink(
        file: interactionFile, symbol: "Room::\(function)", anchor: "fn \(function)(")
    }
  }
}

struct RuleChecks: View {
  @ObservedObject var project: Project

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      HStack {
        Button("Test Rules") { project.command(RuleReport.arguments) }
          .help("Check doors and the expected behavior in \(RuleReport.file).")
        let smoke = project.world?.patrol == true
        Button(smoke ? "Test Rooms" : "Test Route") {
          project.command(["test", smoke ? "tests/smoke.json" : "tests/route.json"])
        }
        .help("Replay the saved quest.")
      }
      if let report = project.ruleResult?.report {
        Label(
          report.passed ? "Rules passed" : "Rule mismatch",
          systemImage: report.passed ? "checkmark.circle" : "exclamationmark.triangle"
        )
        .font(.headline)
        Text(verbatim: report.message).font(.callout).textSelection(.enabled)
          .fixedSize(horizontal: false, vertical: true)
        if !report.passed {
          Button(report.isKeeper ? "Show Keeper" : "Show Door") {
            project.handle { try project.followRuleFailure(source: false) }
          }
          Button(report.sourceLabel(hasRules: project.hasRules)) {
            project.handle { try project.followRuleFailure(source: true) }
          }
        }
      }
    }.disabled(project.busy)
  }
}
