// SPDX-License-Identifier: MIT
import SwiftUI

/// Rectangles are in tiles, including fractional tiles for pixel-based games.
struct RoomGuides {
  struct Mob {
    let name: String
    let areas: [CGRect]
  }

  struct Portal: Identifiable {
    let id: String
    let instance: String?
    let room, destination: Int  // Resolved build order, for World view.
    let rect: CGRect
    let arrival: [Int]
    let name, action: String
    var detail: String { "Portal → \(name) · \(action)" }
  }

  var mobs = [Mob]()
  var portals = [Portal]()
  var availableStarts = [CGPoint]()

  init(_ r: Level, room: Int, world: World, width: Int, height: Int) {
    for actor in r.objects ?? [] {
      if actor.kind == "enemy" {
        let name = world.definitions?.first { $0.id == actor.definition }?.name ?? "Enemy"
        mobs.append(Mob(name: name, areas: [CGRect(x: actor.x, y: actor.y, width: 3, height: 1)]))
      } else if actor.kind == "door", let id = actor.id,
        let j = world.rooms.firstIndex(where: { $0.id == actor.destination }),
        let spawn = world.rooms[j].spawn
      {
        let action = actor.need == 0 && actor.give == 0 ? "Press A" : "Press A when unlocked"
        portals.append(
          Portal(
            id: "instance:" + id, instance: id, room: room, destination: j,
            rect: CGRect(x: actor.x, y: actor.y, width: 1, height: 1),
            arrival: spawn, name: world.rooms[j].name ?? "Room", action: action))
      }
    }
    // Placement uses the compiled row stride, even for small, padded rooms.
    guard !r.scripted, (r.objects?.count ?? 0) < 8,
      world.definitions?.contains(where: { $0.kind == "enemy" }) == true
    else { return }
    var occupied = Set<Int>()
    if let start = r.spawn { occupied.insert(start[1] * r.columns + start[0]) }
    for a in r.objects ?? [] {
      for dx in 0...(a.kind == "enemy" ? 2 : 0) {
        occupied.insert(a.y * r.columns + a.x + dx)
      }
    }
    for (y, row) in r.rows.prefix(height).enumerated() {
      var clear = 0
      for (x, tile) in row.prefix(width).enumerated() {
        clear = "17".contains(tile) || occupied.contains(y * r.columns + x) ? 0 : clear + 1
        if clear >= 3 { availableStarts.append(CGPoint(x: x - 2, y: y)) }
      }
    }
  }

  func detail(at index: Int, stride: Int, mobs showMobs: Bool, portals showPortals: Bool) -> String
  {
    let tile = CGRect(x: index % stride, y: index / stride, width: 1, height: 1)
    var labels = showPortals ? portals.filter { $0.rect.overlaps(tile) }.map(\.detail) : []
    if showMobs {
      for mob in mobs where mob.areas.contains(where: { $0.overlaps(tile) }) {
        labels.append(mob.name + " · roaming area")
      }
    }
    return labels.joined(separator: " · ")
  }
}

extension CGRect {
  fileprivate func overlaps(_ other: CGRect) -> Bool {
    // A shared tile edge is not an occupied pixel.
    !intersection(other).isEmpty
  }
}

/// Optional read-only annotations for movement and transitions implemented in game code.
/// Never part of a save, build input, placement check, or collision mask.
struct GuideFile: Decodable {
  static let path = ".rgb-studio/overlays.json"
  struct Mob: Decodable {
    let room: Int
    let name: String
    let areas: [[Int]]
  }
  struct Portal: Decodable {
    let room, destination: Int
    let rect, arrival: [Int]
    let action: String
  }
  let version: Int
  let sources: [String: String]?
  let mobs: [Mob]
  let portals: [Portal]

  static func read(_ root: URL) -> Result<GuideFile, Error>? {
    guard FileManager.default.fileExists(atPath: root.appendingPathComponent(path).path) else {
      return nil
    }
    return Result {
      let data = try SourceFile.read(path, in: root, limit: 65536).bytes
      return try JSONDecoder().decode(Self.self, from: data)
    }
  }

  func apply(
    to guides: inout [RoomGuides], world: World, files: [String: Data],
    bounds: (Level) -> (Int, Int)
  ) throws {
    try ensureStudio(version == 1 && mobs.count + portals.count <= 256, "Invalid room guides.")
    for (path, hash) in sources ?? [:] {
      try ensureStudio(files[path]?.fingerprint == hash, "Source changed. Check room guides.")
    }
    func resolve(_ id: Int) throws -> Int {
      guard let index = world.rooms.firstIndex(where: { $0.id == id }) else {
        throw StudioError("Unknown room in guides.")
      }
      return index
    }
    func check(_ text: String) throws {
      try ensureStudio(
        (1...96).contains(text.utf8.count)
          && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
          && text.rangeOfCharacter(from: .controlCharacters) == nil, "Invalid guide label.")
    }
    func rect(_ a: [Int], _ room: Int) throws -> CGRect {
      let (w, h) = bounds(world.rooms[room])
      guard a.count == 4, (0..<(8 * w)).contains(a[0]), (0..<(8 * h)).contains(a[1]),
        (1...(8 * w - a[0])).contains(a[2]), (1...(8 * h - a[1])).contains(a[3])
      else { throw StudioError("Guide outside room.") }
      return CGRect(
        x: CGFloat(a[0]) / 8, y: CGFloat(a[1]) / 8, width: CGFloat(a[2]) / 8,
        height: CGFloat(a[3]) / 8)
    }
    var updated = guides
    for mob in mobs {
      try check(mob.name)
      let i = try resolve(mob.room)
      try ensureStudio((1...64).contains(mob.areas.count), "Invalid roaming area.")
      updated[i].mobs.append(.init(name: mob.name, areas: try mob.areas.map { try rect($0, i) }))
    }
    for (n, portal) in portals.enumerated() {
      try check(portal.action)
      let i = try resolve(portal.room)
      let j = try resolve(portal.destination)
      let (w, h) = bounds(world.rooms[j])
      let a = portal.arrival
      try ensureStudio(
        a.count == 2 && (0..<w).contains(a[0]) && (0..<h).contains(a[1]),
        "Portal arrival outside room.")
      updated[i].portals.append(
        .init(
          id: "portal:\(n)", instance: nil, room: i, destination: j,
          rect: try rect(portal.rect, i), arrival: a, name: world.rooms[j].name ?? "Room",
          action: portal.action))
    }
    guides = updated
  }
}

extension RoomGuides {
  static let amber = Color(red: 1, green: 0.64, blue: 0.06)
  static let teal = Color(red: 0, green: 0.75, blue: 0.9)

  func drawMobs(_ ctx: inout GraphicsContext, unit: CGFloat, placing: Bool) {
    let scale = CGAffineTransform(scaleX: unit, y: unit)
    let step = max(5, unit * 0.55)
    for mob in mobs {
      var path = Path()
      for area in mob.areas { path.addRect(area.applying(scale)) }
      if mob.areas.count > 1 { path = path.normalized(eoFill: false) }
      ctx.fill(path, with: .color(Self.amber.opacity(0.35)))
      let box = path.boundingRect
      var lines = Path()
      for x in stride(from: box.minX, to: box.maxX + box.height, by: step) {
        lines.move(to: CGPoint(x: x, y: box.minY))
        lines.addLine(to: CGPoint(x: x - box.height, y: box.maxY))
      }
      var clipped = ctx
      clipped.clip(to: path)
      clipped.stroke(lines, with: .color(Self.amber.opacity(0.85)), lineWidth: 1.2)
      ctx.stroke(path, with: .color(.black.opacity(0.6)), lineWidth: 2.5)
      ctx.stroke(path, with: .color(Self.amber), lineWidth: 1.5)
    }
    if placing {
      let radius = max(1.3, unit * 0.11)
      var dots = Path()
      for p in availableStarts {
        dots.addEllipse(
          in: CGRect(
            x: (p.x + 0.5) * unit - radius, y: (p.y + 0.5) * unit - radius,
            width: 2 * radius, height: 2 * radius))
      }
      ctx.fill(dots, with: .color(Self.amber))
      ctx.stroke(dots, with: .color(.black.opacity(0.7)), lineWidth: 1)
    }
  }

  func drawPortals(_ ctx: inout GraphicsContext, unit: CGFloat, icons: Bool) {
    let scale = CGAffineTransform(scaleX: unit, y: unit)
    for portal in portals {
      let tiles = portal.rect.integral.applying(scale)
      let frame = Path(tiles.insetBy(dx: 0.8, dy: 0.8))
      ctx.fill(frame, with: .color(Self.teal.opacity(0.35)))
      ctx.stroke(frame, with: .color(.black.opacity(0.65)), lineWidth: 2.8)
      ctx.stroke(frame, with: .color(Self.teal), lineWidth: 1.8)
      if portal.rect != portal.rect.integral {
        ctx.fill(Path(portal.rect.applying(scale)), with: .color(Self.teal))
      }
      if icons {
        let diameter = max(7, min(20, unit * 0.8))
        let badge = CGRect(
          x: tiles.maxX - diameter * 0.8, y: tiles.minY - diameter * 0.2,
          width: diameter, height: diameter)
        let circle = Path(ellipseIn: badge)
        ctx.fill(circle, with: .color(Color(red: 0, green: 0.32, blue: 0.43)))
        ctx.stroke(circle, with: .color(.white), lineWidth: 1)
        let arrow = Text(Image(systemName: "arrow.right")).font(
          .system(size: diameter * 0.65, weight: .bold)
        ).foregroundColor(.white)
        ctx.draw(arrow, at: CGPoint(x: badge.midX, y: badge.midY))
      }
    }
  }
}
