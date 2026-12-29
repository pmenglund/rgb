// SPDX-License-Identifier: MIT
import SwiftUI

let collisionFile = "assets/collision.txt"

struct Presets: Codable {
  static let defaultBytes: Data = {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    return (try? encoder.encode(Presets())) ?? Data()
  }()
  var version = 1
  var brush = [[0, 0], [0, -1], [1, 0]]
  var terrainLocked = false
  var actorsLocked = false
  var collisionLocked = true
}

enum ConnectedWall {
  static func resolve(rows: [String], cells: Set<Int>, remove: Bool) throws -> [[Int]] {
    var values = rows.joined().compactMap { Int(String($0), radix: 32) }
    try ensureStudio(
      values.count == 360 && !cells.isEmpty
        && cells.allSatisfy { (1...18).contains($0 % 20) && (1...16).contains($0 / 20) },
      "Keep the brush inside the border.")
    let original = values
    for i in cells { values[i] = remove ? 0 : 16 }
    let offsets = [-20, 1, 20, -1]
    let touched = cells.union(cells.flatMap { i in offsets.map { i + $0 } })
    for i in touched where values[i] >= 16 {
      var mask = 0
      for (bit, d) in offsets.enumerated()
      where values.indices.contains(i + d) && values[i + d] >= 16 {
        mask |= 1 << bit
      }
      values[i] = 16 + mask
    }
    return touched.sorted().filter { values[$0] != original[$0] }.map { [$0, values[$0]] }
  }
}

extension Project {
  var settings: Presets {
    guard let data = files[settingsFile],
      let props = try? JSONDecoder().decode(Presets.self, from: data),
      props.version == 1, props.brush.count <= 360,
      props.brush.allSatisfy({
        $0.count == 2 && (-20...20).contains($0[0]) && (-18...18).contains($0[1])
      })
    else { return Presets() }
    return props
  }
  func updateSettings(_ block: (inout Presets) -> Void) {
    handle {
      var p = settings
      block(&p)
      try apply(change("Update brushes and locks", [settingsFile: try settingsData(p)]))
    }
  }
  func stamp(remove: Bool) throws -> ChangeSet {
    try ensureStudio(!settings.terrainLocked && !locked, "Terrain is locked.")
    guard let roomData = level else { throw StudioError("Choose a room.") }
    var cells = Set<Int>()
    for d in remove ? [[0, 0]] : settings.brush {
      let x = cell % 20 + d[0]
      let y = cell / 20 + d[1]
      try ensureStudio(
        (1...18).contains(x) && (1...16).contains(y), "Brush extends outside the room.")
      cells.insert(y * 20 + x)
    }
    let changes = try ConnectedWall.resolve(rows: roomData.rows, cells: cells, remove: remove)
    let labels = changes.map { "(\($0[0]%20), \($0[0]/20)) → \($0[1])" }
    return try asset(
      worldFile, "terrain", ["points": changes], title: remove ? "Remove wall" : "Stamp brush",
      description: labels.joined(separator: "  "))
  }
  func collision(_ cells: Set<Int>? = nil, solid: Bool? = nil) throws -> ChangeSet {
    try ensureStudio(!settings.collisionLocked, "Collision is locked.")
    guard var bytes = files[collisionFile], bytes.count == 721, (0...1).contains(room),
      (0..<360).contains(cell)
    else { throw StudioError("Invalid mask.") }
    var changes = [String]()
    for pos in (cells ?? [cell]).sorted() {
      try ensureStudio(
        (1...18).contains(pos % 20) && (1...16).contains(pos / 20), "Keep the boundary solid.")
      let i = room * 360 + pos
      let old = bytes[i]
      bytes[i] = (solid ?? (old != 49)) ? 49 : 48
      if bytes[i] != old {
        changes.append("(\(pos%20),\(pos/20)) → " + (bytes[i] == 49 ? "solid" : "clear"))
      }
    }
    return try change(
      "Change collision", [collisionFile: bytes], details: changes.joined(separator: ", "))
  }
  func askCollision(_ cells: Set<Int>) throws {
    try ensureStudio(
      !settings.collisionLocked && !cells.isEmpty, "Unlock collision and select cells.")
    let rev = revision
    let index = room
    let points = cells.sorted().map { "(\($0%20),\($0/20))" }.joined(separator: ", ")
    var e = Evidence(
      title: "Collision in " + (level?.name ?? "room"),
      facts: "Only these cells are in scope: " + points)
    e.change = "Return exactly SOLID or CLEAR for the selected cells."
    e.receive = { [weak self] reply in
      guard let self else { return }
      let action = reply.trimmingCharacters(in: .whitespacesAndNewlines)
      try ensureStudio(rev == revision && index == room && ["SOLID", "CLEAR"].contains(action))
      pending = try collision(cells, solid: action == "SOLID")
    }
    evidence = withBudget(e)
  }
  func placement(_ kind: String, to destination: Int) throws -> ChangeSet {
    guard let world, world.rooms.indices.contains(destination),
      ["door", "switch", "npc"].contains(kind)
    else { throw StudioError("Choose a placement and destination.") }
    let object: [String: Any] = [
      "kind": kind, "x": cell % 20, "y": cell / 20,
      "tile": kind == "door" ? 8 : kind == "switch" ? 10 : 14,
      "need": 0, "give": kind == "switch" ? 1 : 0,
      "target": kind == "door" ? (world.rooms[destination].name ?? "") : "", "text": "",
      "locked": "",
    ]
    return try asset(
      worldFile, "place", ["object": object], title: "Place " + kind, description: "Selected cell")
  }
  func paths() -> String {
    guard let level else { return "Unknown" }
    var walls = Set<Int>()
    if let data = files[collisionFile], data.count == 721, room < 2 {
      walls = Set((0..<360).filter { data[room * 360 + $0] == 49 })
    } else {
      walls = Set(
        level.rows.joined().enumerated().compactMap {
          ["1", "7"].contains(String($0.element)) ? $0.offset : nil
        })
    }
    guard !walls.contains(cell) else { return "Solid tile" }
    var queue = [cell]
    var seen: Set<Int> = [cell]
    while let i = queue.popLast() {
      for n in [i - 20, i + 20, i - 1, i + 1]
      where (0..<360).contains(n) && abs(n % 20 - i % 20) <= 1 && !walls.contains(n)
        && seen.insert(n).inserted
      { queue.append(n) }
    }
    return "\(seen.count) reachable tiles"
  }
}

struct LayerInspector: View {
  @ObservedObject var p: Project
  @State private var destination = 0
  @State private var kind = "door"
  @State private var group = Set<Int>()
  func flag(_ key: WritableKeyPath<Presets, Bool>) -> Binding<Bool> {
    Binding(
      get: { p.settings[keyPath: key] },
      set: { value in p.updateSettings { $0[keyPath: key] = value } })
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Text("Layers").font(.headline)
      Toggle("Show terrain", isOn: $p.terrainVisible)
      Toggle("Lock terrain", isOn: flag(\.terrainLocked))
      Toggle("Show collision", isOn: $p.collisionVisible)
      Toggle("Lock collision", isOn: flag(\.collisionLocked))
      Toggle("Lock actors", isOn: flag(\.actorsLocked))
      Text("(\(p.cell%20), \(p.cell/20)) · " + p.paths()).font(.caption)
      Button("Toggle Solid") { p.handle { try p.apply(p.collision()) } }.disabled(
        p.settings.collisionLocked)
      Divider()
      Text("Connected wall brush").font(.headline)
      HStack {
        Button("Add Cell") { group.insert(p.cell) }
        Button("Save \(group.count)") {
          let anchor = p.cell
          p.updateSettings {
            $0.brush = group.sorted().map { [$0 % 20 - anchor % 20, $0 / 20 - anchor / 20] }
          }
          group = []
        }.disabled(group.isEmpty)
      }
      HStack {
        Button("Toggle Group…") { p.handle { p.pending = try p.collision(group) } }
        Button("Ask Codex…") { p.handle { try p.askCollision(group) } }
      }.disabled(p.settings.collisionLocked || group.isEmpty)
      HStack {
        Button("Stamp…") { p.handle { p.pending = try p.stamp(remove: false) } }
        Button("Erase…") { p.handle { p.pending = try p.stamp(remove: true) } }
      }.disabled(p.settings.terrainLocked)
      Divider()
      Picker("Place", selection: $kind) {
        Text("Door").tag("door")
        Text("Trigger").tag("switch")
        Text("Actor").tag("npc")
      }
      if kind == "door", let w = p.world {
        Picker("Link", selection: $destination) {
          ForEach(w.rooms.indices, id: \.self) { i in Text(w.rooms[i].name ?? "Room").tag(i) }
        }
      }
      HStack {
        Button("Place") {
          p.handle {
            try p.apply(p.placement(kind, to: destination))
          }
        }
        Button("Remove") {
          p.handle {
            try p.apply(
              p.asset(
                worldFile, "remove", ["slot": p.slot], title: "Remove object",
                description: "Selected placement"))
            p.slot = -1
          }
        }.disabled(p.actor == nil)
      }.disabled(p.settings.actorsLocked)
    }.onChange(of: p.room) { group = [] }
  }
}

struct AnimationPanel: View {
  @ObservedObject var p: Project
  let world: World
  var body: some View {
    Toggle("Onion skin", isOn: $p.guides)
    TimelineView(.animation(minimumInterval: 1.0 / 30)) { time in
      let index =
        32 + (Int(time.date.timeIntervalSinceReferenceDate * 60) / max(1, world.ticks))
        % max(1, min(4, world.frames))
      SpriteImage(colors: world.art[index].compactMap(\.wholeNumberValue), ink: p.ink(index)).frame(
        width: 80, height: 80)
    }
    Stepper(
      "Walk frames \(world.frames)",
      value: Binding(get: { world.frames }, set: { update($0, world.ticks) }),
      in: 1...(world.sprites?.first { $0.role == "player" }?.cells.count ?? 4))
    Stepper(
      "Ticks \(world.ticks)",
      value: Binding(get: { world.ticks }, set: { update(world.frames, $0) }), in: 1...32)
    HStack {
      ForEach(0..<min(4, max(1, world.frames)), id: \.self) { f in
        Button(String(f + 1)) { p.selectArt(32 + f) }
      }
    }
  }
  func update(_ frames: Int, _ ticks: Int) {
    p.handle {
      try p.apply(
        p.asset(
          worldFile, "timing", ["ticks": ticks, "frames": frames], title: "Adjust walk cycle",
          description: "Player animation"))
    }
  }
}
