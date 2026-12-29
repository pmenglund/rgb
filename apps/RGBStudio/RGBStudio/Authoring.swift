// SPDX-License-Identifier: MIT
import ImageIO
import SwiftUI
import UniformTypeIdentifiers

struct Level: Decodable {
  struct Actor: Decodable {
    let id, definition: String?
    let overrides: ObjectFields?
    let interval, destination: Int?
    let kind: String
    let x, y, tile: Int
    let target: String
    let need, give: UInt8?
    let text, locked: String?
  }
  let name: String?
  let id: Int?
  let spawn: [Int]?
  let rows: [String]
  var columns: Int { rows.first?.utf8.count ?? 20 }
  var scripted: Bool { columns == 80 && rows.count == 18 }
  var mapSize: RoomSize { RoomSize(width: columns, height: rows.count) }
  let objects: [Actor]?
}

struct World: Decodable {
  enum CodingKeys: String, CodingKey {
    case version, definitions, sheets, sprites, patrol, rooms, art, frames, ticks
    case nextID = "next_id"
  }
  var version, nextID: Int?
  var definitions: [ObjectDefinition]?
  var sheets: [SpriteSheet]?
  var sprites: [NamedSprite]?
  var patrol: Bool?
  let rooms: [Level]
  let art: [String]
  let frames, ticks: Int
  static func read(_ data: Data) throws -> World {
    let decoder = JSONDecoder()
    let world: World
    if let cached = cache.object(forKey: data as NSData) { return cached.value }
    if (try? decoder.decode(Header.self, from: data))?.version == 3 {
      let bytes = try Author.run(data, "resolve", [:]).0
      world = try decoder.decode(World.self, from: bytes)
    } else if let w = try? decoder.decode(World.self, from: data) {
      world = w
    } else {
      let level = try decoder.decode(Level.self, from: data)
      world = World(rooms: [level], art: [], frames: 1, ticks: 1)
    }
    try ensureStudio(
      (1...24).contains(world.rooms.count) && (world.art.isEmpty || world.art.count == 72)
        && world.rooms.allSatisfy { level in
          let width = level.columns
          let height = level.rows.count
          return (world.version == 3 || (width == 20 && height == 18))
            && (((20...32).contains(width) && (18...32).contains(height)) || level.scripted)
            && level.rows.allSatisfy { $0.utf8.count == width && $0.count == width }
            && (level.objects ?? []).count <= 8
            && (level.objects ?? []).allSatisfy {
              (0..<width).contains($0.x) && (0..<height).contains($0.y)
            }
        } && world.art.allSatisfy { $0.count == 64 }, "Unsupported room or sprite dimensions.")
    cache.setObject(Box(world), forKey: data as NSData)
    return world
  }
  private struct Header: Decodable { let version: Int }
  private final class Box {
    let value: World
    init(_ value: World) { self.value = value }
  }
  private static let cache: NSCache<NSData, Box> = {
    let c = NSCache<NSData, Box>()
    c.countLimit = 6
    return c
  }()
  var sentries: [String] {
    rooms.flatMap { room in
      (room.objects ?? []).filter { $0.kind == "enemy" }.map {
        "\(room.name ?? "Room") · (\($0.x), \($0.y))"
      }
    }
  }
}

// Complete poses are edited in their authored orientation. The compiler builds the mirrors.
struct Metasprite: Codable {
  var width, height, ticks: Int
  var hitbox: [Int]
  var frames: [String]
  var slots: Int { width / 8 * (height / 8) }
  var maxFrames: Int { 108 / slots }

  static func read(_ bytes: Data) throws -> Self {
    let doc = try JSONSerialization.jsonObject(with: bytes) as? [String: Any]
    try ensureStudio(doc?.count == 5, "Unexpected fields in metasprite.json.")
    let actor = try JSONDecoder().decode(Self.self, from: bytes)
    try actor.validate()
    return actor
  }

  func validate() throws {
    try ensureStudio(
      (8...80).contains(width) && (8...144).contains(height) && width % 8 == 0
        && height % 8 == 0 && slots <= 40,
      "Use multiples of 8 within 40 sprites and 10 per scanline.")
    try ensureStudio(
      (1...255).contains(ticks) && (1...maxFrames).contains(frames.count),
      "Choose 1–255 ticks and up to \(maxFrames) poses at this size.")
    try ensureStudio(
      hitbox.count == 4 && (0..<width).contains(hitbox[0]) && (0..<height).contains(hitbox[1])
        && (1...(width - hitbox[0])).contains(hitbox[2])
        && (1...(height - hitbox[1])).contains(hitbox[3]), "The hitbox must fit the artwork.")
    try ensureStudio(
      frames.allSatisfy {
        $0.utf8.count == width * height && $0.utf8.allSatisfy { (48...51).contains($0) }
      }, "Every pose needs \(width * height) shades from 0 through 3.")
  }

  func shades(_ frame: Int) -> [Int] { frames[frame].utf8.map { Int($0) - 48 } }

  mutating func resize(_ w: Int, _ h: Int) throws {
    var resized = self
    resized.width = w
    resized.height = h
    try ensureStudio(
      (8...80).contains(w) && (8...144).contains(h) && w % 8 == 0 && h % 8 == 0
        && resized.slots <= 40 && frames.count <= resized.maxFrames,
      "That size exceeds the sprite or tile budget. Remove poses or choose a smaller size.")
    let dx = (w - width) / 2
    let dy = (h - height) / 2
    resized.frames = frames.map { frame in
      let src = Array(frame.utf8)
      var dst = Array(repeating: UInt8(48), count: w * h)
      for y in 0..<height where (0..<h).contains(y + dy) {
        for x in 0..<width where (0..<w).contains(x + dx) {
          dst[(y + dy) * w + x + dx] = src[y * width + x]
        }
      }
      return String(decoding: dst, as: UTF8.self)
    }
    let bw = min(w, hitbox[2])
    let bh = min(h, hitbox[3])
    resized.hitbox = [
      min(w - bw, max(0, hitbox[0] + dx)),
      min(h - bh, max(0, hitbox[1] + dy)), bw, bh,
    ]
    try resized.validate()
    self = resized
  }
}

// Indices 72 and up address named views of four existing world tiles.
struct TilePose: Decodable {
  let name: String
  let tiles: [Int]

  static func read(_ bytes: Data) throws -> [Self] {
    let poses = try JSONDecoder().decode([Self].self, from: bytes)
    try ensureStudio(
      (1...128).contains(poses.count)
        && poses.allSatisfy {
          (1...48).contains($0.name.count) && $0.tiles.count == 4 && Set($0.tiles).count == 4
            && $0.tiles.allSatisfy { (0..<72).contains($0) }
        }, "Each pose needs a name and four distinct tiles from 0 to 71.")
    return poses
  }

  private func location(_ pixel: Int) -> (Int, Int) {
    let x = pixel % 16
    let y = pixel / 16
    return (y / 8 * 2 + x / 8, y % 8 * 8 + x % 8)
  }

  func address(_ pixel: Int) -> (Int, Int) {
    let (quadrant, offset) = location(pixel)
    return (tiles[quadrant], offset)
  }

  func pixels(in art: [String]) throws -> [Int] {
    try ensureStudio(art.count == 72)
    let parts = tiles.map { art[$0].compactMap(\.wholeNumberValue) }
    try ensureStudio(parts.allSatisfy { $0.count == 64 })
    return (0..<256).map { pixel in
      let (quadrant, offset) = location(pixel)
      return parts[quadrant][offset]
    }
  }
}

extension Project {
  func pose(_ n: Int) -> TilePose? {
    guard n >= 72, poses.indices.contains(n - 72) else { return nil }
    return poses[n - 72]
  }

  func sharedQuadrants(_ n: Int) -> [[String]] {
    guard let current = pose(n) else { return [] }
    return current.tiles.map { part in
      poses.enumerated().compactMap { i, other in
        i + 72 != n && other.tiles.contains(part) ? other.name : nil
      }
    }
  }

  func tileImage(_ index: Int, transparent: Bool = false) -> SpriteImage? {
    guard let art = world?.art else { return nil }
    if let pose = pose(index) {
      guard let colors = try? pose.pixels(in: art) else { return nil }
      return SpriteImage(colors: colors, columns: 16, transparent: transparent, ink: ink(index))
    }
    guard art.indices.contains(index) else { return nil }
    return SpriteImage(
      colors: art[index].compactMap(\.wholeNumberValue), transparent: transparent, ink: ink(index))
  }

  func artLabel(_ n: Int) -> String {
    if let picture { return picture.name }
    if let pose = pose(n) { return pose.name }
    return metasprite == nil ? "Frame \(n)" : "Pose \(n + 1)"
  }
  var artWidth: Int { picture?.width ?? metasprite?.width ?? (pose(tile) == nil ? 8 : 16) }
  var artHeight: Int { picture?.height ?? metasprite?.height ?? (pose(tile) == nil ? 8 : 16) }
  var lastFrame: Int {
    metasprite.map { $0.frames.count - 1 } ?? (files[worldFile] == nil ? 7 : 71 + poses.count)
  }

  func normalizeArt(_ change: ChangeSet) {
    guard change.paths.contains(metaFile) else { return }
    tile = min(tile, lastFrame)
    if let before = change.before[metaFile].flatMap({ try? Metasprite.read($0) }),
      let after = change.after[metaFile].flatMap({ try? Metasprite.read($0) }),
      before.width != after.width || before.height != after.height
        || before.frames.count != after.frames.count
    {
      selectedPixels = []
    }
  }

  func characterChange(_ actor: Metasprite, _ title: String) throws -> ChangeSet {
    try actor.validate()
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    return try change(title, [metaFile: try encoder.encode(actor) + Data([10])])
  }
}

struct Author {
  struct Response: Decodable {
    let version: Int
    let bytes: [UInt8]?
    let pixels: [Int]?
    let error: String?
  }
  static func run(_ data: Data, _ operation: String, _ args: [String: Any]) throws -> (Data, [Int])
  {
    var request = args
    request["bytes"] = [UInt8](data)
    request["version"] = 1
    request["op"] = operation
    let input = try JSONSerialization.data(withJSONObject: request)
    let output = try Run.execute(
      Run.helper("rgb-studio"), ["author"], input: input, limit: 1_048_576, timeout: 10)
    let result = try JSONDecoder().decode(Response.self, from: output)
    guard result.version == 1, let bytes = result.bytes else {
      throw StudioError(result.error ?? "Invalid edit.")
    }
    return (Data(bytes), result.pixels ?? [])
  }
}

extension Project {
  var world: World? { files[mapFile].flatMap { try? World.read($0) } }
  var level: Level? {
    guard let w = world, w.rooms.indices.contains(room) else { return nil }
    return w.rooms[room]
  }
  var actor: Level.Actor? {
    guard let actors = level?.objects, actors.indices.contains(slot) else { return nil }
    return actors[slot]
  }
  var tilePath: String {
    metasprite != nil
      ? metaFile : files[worldFile] != nil ? worldFile : (tile == 2 ? playerFile : artFile)
  }
  func pixels(_ tile: Int, data: [String: Data]? = nil) throws -> [Int] {
    let data = data ?? files
    if let picture {
      guard let bytes = data[spriteSource],
        let snapshot = try SpriteBook.read(bytes).sprites.first(where: { $0.id == picture.id })
      else { throw StudioError("Missing sprite.") }
      return snapshot.shades
    }
    if let bytes = data[metaFile] {
      let actor = try Metasprite.read(bytes)
      try ensureStudio(actor.frames.indices.contains(tile))
      return actor.shades(tile)
    }
    if let bytes = data[worldFile] {
      let world = try World.read(bytes)
      if let pose = pose(tile) { return try pose.pixels(in: world.art) }
      try ensureStudio(world.art.indices.contains(tile))
      return world.art[tile].compactMap(\.wholeNumberValue)
    }
    let player = tile == 2
    guard let bytes = data[player ? playerFile : artFile] else {
      throw StudioError("Unavailable sprite.")
    }
    return try Author.run(bytes, "png", ["width": player ? 8 : 64, "frame": player ? 0 : tile]).1
  }

  enum PNGFormat: String, CaseIterable {
    case displayed = "As Displayed"
    case grayscale = "Indexed Grayscale"
  }
  func exportFrame(_ format: PNGFormat = .grayscale) throws -> Data {
    let shades = try pixels(tile)
    try ensureStudio(
      shades.count == artWidth * artHeight && shades.allSatisfy { (0...3).contains($0) },
      "The frame requires \(artWidth * artHeight) pixels in shades 0 through 3.")
    if format == .displayed {
      let palette = picture == nil ? ink(tile) : .monochrome
      let rgba = try palette.colors.enumerated().map { i, value -> [UInt8] in
        guard let c = NSColor(value).usingColorSpace(.sRGB) else {
          throw StudioError("Invalid palette color.")
        }
        return [
          c.redComponent, c.greenComponent, c.blueComponent, palette.sprite && i == 0 ? 0 : 1,
        ]
        .map { UInt8(clamping: Int(($0 * 255).rounded())) }
      }
      // The palette bytes already describe sRGB. A device RGB bitmap would
      // reinterpret them in the current display profile on wide-gamut Macs.
      let bytes = Data(shades.flatMap { rgba[$0] })
      let data = NSMutableData()
      guard let space = CGColorSpace(name: CGColorSpace.sRGB),
        let provider = CGDataProvider(data: bytes as CFData),
        let image = CGImage(
          width: artWidth, height: artHeight, bitsPerComponent: 8,
          bitsPerPixel: 32, bytesPerRow: artWidth * 4, space: space,
          bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider,
          decode: nil, shouldInterpolate: false, intent: .defaultIntent),
        let encoder = CGImageDestinationCreateWithData(
          data, UTType.png.identifier as CFString, 1, nil)
      else { throw StudioError("Could not prepare a color image.") }
      CGImageDestinationAddImage(encoder, image, nil)
      try ensureStudio(CGImageDestinationFinalize(encoder), "Could not encode an RGBA PNG.")
      return data as Data
    }
    // Export the selected model frame only. Guides and selection are view state.
    return try Author.run(
      Data(shades.map(UInt8.init)), "export_frame", ["width": artWidth, "height": artHeight]
    ).0
  }

  func asset(
    _ path: String, _ operation: String, _ args: [String: Any], title: String, description: String
  ) throws -> ChangeSet {
    if operation == "terrain" {
      try ensureStudio(!locked && !settings.terrainLocked, "Unlock terrain first.")
      if linked, let level, let points = args["points"] as? [[Int]] {
        let size = roomSize(level)
        try ensureStudio(
          points.allSatisfy(size.permits), "Keep the outside of the room enclosed with walls.")
      }
    }
    if ["place", "remove"].contains(operation) {
      try ensureStudio(!settings.actorsLocked, "Unlock actors first.")
    }
    guard let data = files[path] else { throw StudioError("Missing asset.") }
    var input = args
    input["room"] = room
    let bytes = try Author.run(data, operation, input).0
    return try change(title, [path: bytes], details: description)
  }
  func move(_ x: Int, room index: Int, slot target: Int) throws -> ChangeSet {
    try ensureStudio(!settings.actorsLocked, "Unlock actors first.")
    guard let w = world, w.rooms.indices.contains(index), let actors = w.rooms[index].objects,
      actors.indices.contains(target), actors[target].kind == "enemy", let bytes = files[worldFile]
    else { throw StudioError("Select one sentry.") }
    let actor = actors[target]
    let result = try Author.run(bytes, "move", ["room": index, "slot": target, "x": x]).0
    return try change(
      "Move sentry", [worldFile: result],
      details:
        "\(w.rooms[index].name ?? "Room") · row \(actor.y) · patrol \(actor.x)–\(actor.x+2) → \(x)–\(x+2). All other placements stay fixed."
    )
  }
  func askMove() {
    guard let actor, actor.kind == "enemy", let level, let world,
      level.rows.indices.contains(actor.y)
    else { return }
    let index = room
    let target = slot
    let rev = revision
    let scope = ProposalScope(selection: nav.selected, locked: true)
    let uses = world.sentries.count
    var packet = Evidence(
      title: "\(level.name ?? "Room") · Sentry (\(actor.x), \(actor.y))",
      facts:
        "Sentry at (\(actor.x), \(actor.y)). The next two squares to its right must be clear. Row \(actor.y) from column zero is \(level.rows[actor.y]). Walls are 1 and 7. Shared frames 36 and 37 and Room::drone affect \(uses) sentries. Never alter shared art or code from this placement.",
      attachments: [
        "Occupied cells": (level.objects ?? []).map { "\($0.kind) (\($0.x),\($0.y))" }.joined(
          separator: ", ")
      ])
    packet.change =
      "Only the starting column of this placement. Return one decimal integer from 0 to \(level.columns - 3). If shared changes are needed return EXPAND instead."
    packet.expand = { [weak self] in
      guard let self, revision == rev else { throw StudioError("Select the sentry again.") }
      try verifyDisk()
      return try artPacket(36, selection: [])
    }
    packet.receive = { [weak self] response in
      guard let self else { return }
      try ensureStudio(revision == rev)
      let value = response.trimmingCharacters(in: .whitespacesAndNewlines)
      if value == "EXPAND" {
        throw StudioError(
          "Blink needs shared frames 36–37 and the Rust drawing rule. Decline here or select those resources for a new review."
        )
      }
      guard let x = Int(value), String(x) == value else {
        throw StudioError("Only an integer column is permitted.")
      }
      if linked { try scope.validate(self) }
      pending = try move(x, room: index, slot: target)
      if linked { pending?.scope = scope }
    }
    evidence = withBudget(packet)
  }
  func artChange(tile n: Int, points: [[Int]]) throws -> ChangeSet {
    if let picture { return try paintPicture(picture, points) }
    if let pose = pose(n), var bytes = files[worldFile] {
      var edits: [Int: [[Int]]] = [:]
      var seen = Set<Int>()
      let current = try pixels(n)
      for point in points {
        try ensureStudio(
          point.count == 2 && current.indices.contains(point[0])
            && (0...3).contains(point[1]) && seen.insert(point[0]).inserted)
        if current[point[0]] == point[1] { continue }
        let (frame, offset) = pose.address(point[0])
        edits[frame, default: []].append([offset, point[1]])
      }
      // Publish a single undo step only after every touched quadrant validates.
      for (frame, pixels) in edits.sorted(by: { $0.key < $1.key }) {
        bytes = try Author.run(bytes, "art", ["room": room, "frame": frame, "points": pixels]).0
      }
      let shared = poses.filter { other in other.tiles.contains { edits[$0] != nil } }
      var patch = try change(
        "Paint \(pose.name)", [worldFile: bytes],
        details: "Affects " + shared.map(\.name).joined(separator: ", "))
      patch.art = n
      if linked { patch.scope = ProposalScope(selection: nav.selected, locked: false, tile: n) }
      return patch
    }
    if var actor = metasprite {
      try ensureStudio(actor.frames.indices.contains(n) && !points.isEmpty)
      var frame = Array(actor.frames[n].utf8)
      var seen = Set<Int>()
      for point in points {
        try ensureStudio(
          point.count == 2 && frame.indices.contains(point[0])
            && (0...3).contains(point[1]) && seen.insert(point[0]).inserted)
        frame[point[0]] = UInt8(point[1] + 48)
      }
      actor.frames[n] = String(decoding: frame, as: UTF8.self)
      var patch = try characterChange(actor, "Paint pose \(n + 1)")
      patch.art = n
      return patch
    }
    let relay = files[worldFile] != nil
    let path = relay ? worldFile : n == 2 ? playerFile : artFile
    let uses = world?.sentries.count ?? 0
    var details =
      "Frame \(n) · \(points.count) selected pixels"
      + ((n == 36 || n == 37) ? " · \(uses) sentries" : "")
    if let sprite = world?.sprites?.first(where: { $0.tiles.contains(n) }) {
      details += "\nShared Art · " + usage(sprite)
    }
    if let s = world?.sprites?.first(where: { $0.isStatic && $0.tiles.contains(n) }),
      var bytes = files[worldFile]
    {
      for t in s.tiles {
        bytes = try Author.run(bytes, "art", ["room": room, "frame": t, "points": points]).0
      }
      var edit = try change("Draw on " + s.name, [worldFile: bytes], details: details)
      edit.art = n
      edit.scope = ProposalScope(selection: nav.selected, locked: false, tile: n)
      return edit
    }
    var patch = try asset(
      path, relay ? "art" : "png",
      ["width": n == 2 ? 8 : 64, "frame": (!relay && n == 2) ? 0 : n, "points": points],
      title: "Paint frame \(n)", description: details)
    patch.art = n
    if linked { patch.scope = ProposalScope(selection: nav.selected, locked: false, tile: n) }
    return patch
  }
  func askArt() {
    handle { evidence = withBudget(try artPacket(tile, selection: selectedPixels)) }
  }
  func artPacket(_ n: Int, selection: Set<Int>) throws -> Evidence {
    let rev = revision
    let scope = ProposalScope(selection: nav.selected, locked: false, tile: n)
    let p = try pixels(n)
    let indices = selection.isEmpty ? Array(p.indices) : selection.sorted()
    try ensureStudio(indices.allSatisfy { p.indices.contains($0) })
    let selected = indices.map { "\($0)=\(p[$0])" }.joined(separator: " ")
    var packet = Evidence(
      title: "\(artLabel(n)) · \(indices.count) pixels",
      facts:
        "\(artWidth) × \(artHeight). Row-major indices 0–\(p.count - 1). Palette 0 \(metasprite == nil ? "white" : "transparent") to 3 black. Selected pixels: \(selected)"
    )
    if [36, 37].contains(n), let w = world, w.art.count == 72 {
      let adjacent = 73 - n
      packet.attachments["Shared usages"] = w.sentries.joined(separator: "\n")
      packet.attachments["Frame \(adjacent) · read-only"] = w.art[adjacent]
      let lines = text("src/game.rs").components(separatedBy: "\n")
      if let i = lines.firstIndex(where: { $0.contains("tile: 36") }) {
        packet.attachments["Drawing rule · read-only"] = lines[
          max(0, i - 5)..<min(lines.count, i + 4)
        ].joined(separator: "\n")
      }
    }
    packet.change =
      "Return only a JSON array of [index,shade] integer pairs for selected pixels. Do not edit other frames."
    packet.receive = { [weak self] result in
      guard let self else { return }
      try ensureStudio(rev == revision)
      let points = try JSONDecoder().decode([[Int]].self, from: Data(result.utf8))
      try ensureStudio(
        !points.isEmpty && points.count <= indices.count
          && points.allSatisfy {
            $0.count == 2 && indices.contains($0[0]) && (0...3).contains($0[1])
          } && Set(points.map { $0[0] }).count == points.count,
        "One or more pixels fall outside this selection.")
      if linked { try scope.validate(self) }
      pending = try artChange(tile: n, points: points)
    }
    return packet
  }

  func stroke(_ points: [[Int]], erasing: Bool = false) {
    handle {
      try ensureStudio(!locked, "Unlock terrain first.")
      try apply(
        asset(
          mapFile, "terrain", ["points": points],
          title: erasing ? "Erase terrain" : "Paint terrain",
          description: "\(points.count) cells"), reviewed: false)
    }
  }
}

struct SpriteImage: View {
  let colors: [Int]
  var columns = 8
  var transparent = false
  var ink: Ink = .monochrome
  static let palette: [Color] = [
    Color(red: 0.91, green: 0.95, blue: 0.8), Color(red: 0.61, green: 0.76, blue: 0.5),
    Color(red: 0.3, green: 0.5, blue: 0.42), Color(red: 0.09, green: 0.19, blue: 0.19),
  ]
  var body: some View {
    Canvas { ctx, size in
      let u = size.width / CGFloat(columns)
      for (i, c) in colors.enumerated()
      where ink.colors.indices.contains(c) && (!(transparent || ink.sprite) || c != 0) {
        ctx.fill(
          Path(
            CGRect(
              x: CGFloat(i % columns) * u, y: CGFloat(i / columns) * u, width: u + 0.1,
              height: u + 0.1)),
          with: .color(ink.colors[c]))
      }
    }.aspectRatio(CGFloat(columns) / CGFloat(max(1, colors.count / columns)), contentMode: .fit)
  }
}
