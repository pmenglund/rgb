// SPDX-License-Identifier: MIT
import SwiftUI

/// Indexed pixels remain 0...3. Only the presentation of those indices changes.
struct Ink {
  var colors: [Color]
  var bankIndex: Int?
  var sprite = false
  var label = ""
  static let monochrome = Ink(colors: SpriteImage.palette)

  static func rgb(_ word: UInt16) -> Color {
    // Use the same 5-bit replication as Pocket's rgb-emulator color decoder.
    func channel(_ shift: Int) -> Double {
      let v = Int(word >> shift) & 31
      return Double((v << 3) | (v >> 2)) / 255
    }
    return Color(.sRGB, red: channel(0), green: channel(5), blue: channel(10))
  }
}

/// The profile is read-only. A validated bank can be edited in the project draft.
struct GameColors {
  static let file = "assets/colors.bin"
  static let path = ".rgb-studio/palettes.json"

  struct Profile: Decodable {
    struct Room: Decodable {
      let base: Int
      let rows: [String: Int]?
    }
    let version: Int
    let rooms: [String: Room]
    let objects: [String: Int]
    let detailRooms: [Int]?
  }

  private struct Layout: Decodable {
    let tiles: [Int]
    let details: [[Int]]
  }
  struct Detail {
    let brush: Int
    let editable: Int?
    let pixels: String
  }

  let mapping, bankFile: SourceFile
  let profile: Profile
  let details: [Int: Detail]

  static func read(_ root: URL) -> Result<GameColors, Error>? {
    guard FileManager.default.fileExists(atPath: root.appendingPathComponent(path).path) else {
      return nil
    }
    return Result { try GameColors(root: root) }
  }

  private init(root: URL) throws {
    mapping = try SourceFile.read(Self.path, in: root, limit: 32768)
    let data = mapping.bytes
    let p = try JSONDecoder().decode(Profile.self, from: data)
    try ensureStudio(p.version == 1 && p.rooms.count <= 24, "Invalid color profile.")
    for (id, rule) in p.rooms {
      try ensureStudio(
        Int(id).map { $0 >= 0 && String($0) == id } == true
          && (0..<8).contains(rule.base), "Invalid room palette.")
      for (row, number) in rule.rows ?? [:] {
        try ensureStudio(
          Int(row).map { (0..<32).contains($0) && String($0) == row } == true
            && (0..<8).contains(number), "Invalid row palette.")
      }
    }
    for (key, number) in p.objects {
      try ensureStudio(
        Int(key).map { (0..<72).contains($0) && String($0) == key } == true
          && (0..<8).contains(number), "Invalid sprite palette.")
    }
    profile = p
    bankFile = try SourceFile.read(Self.file, in: root, limit: 128)
    if let order = p.detailRooms {
      try ensureStudio(
        !order.isEmpty && order.count <= 24 && Set(order).count == order.count,
        "Invalid detail room order.")
      details = try Self.readDetails(root)
    } else {
      details = [:]
    }
  }

  static func decode(_ bytes: Data) throws -> [Ink] {
    try ensureStudio(bytes.count == 128, "Expected 16 Game Boy Color palettes.")
    return (0..<16).map { n in
      let colors = (0..<4).map { i -> Color in
        let j = 8 * n + i * 2
        return Ink.rgb(UInt16(bytes[j]) | (UInt16(bytes[j + 1]) << 8))
      }
      return Ink(
        colors: colors, bankIndex: n, sprite: n >= 8,
        label: n >= 8 ? "Sprite palette \(n-8)" : "BG palette \(n)")
    }
  }

  // A decorated cell retains its special graphic only while its original brush remains.
  // Some detail graphics are themselves editable tiles. Resolve those from the live draft.
  private static func readDetails(_ root: URL) throws -> [Int: Detail] {
    let data = try SourceFile.read("assets/detail.json", in: root, limit: 131072).bytes
    let map = try JSONDecoder().decode(Layout.self, from: data)
    let bytes = try SourceFile.read("assets/detail.2bpp", in: root, limit: 4096).bytes
    let count = bytes.count / 16
    try ensureStudio(
      count > 0 && bytes.count % 16 == 0 && map.tiles.count == 72
        && map.tiles.allSatisfy { (0..<count).contains($0) }, "Invalid detail tile bank.")
    var result = [Int: Detail]()
    var decoded = [Int: String]()
    for entry in map.details {
      guard entry.count == 3, entry[0] >= 0, result[entry[0]] == nil,
        (0..<32).contains(entry[1]), (0..<count).contains(entry[2])
      else {
        throw StudioError("Invalid background detail.")
      }
      let tile = entry[2]
      if decoded[tile] == nil {
        let pixels = (0..<64).map { i -> UInt8 in
          let start = tile * 16 + i / 8 * 2
          let bit = 7 - i % 8
          let low = (bytes[start] >> bit) & 1
          let high = (bytes[start + 1] >> bit) & 1
          return 48 + low + high * 2
        }
        decoded[tile] = String(decoding: pixels, as: UTF8.self)
      }
      result[entry[0]] = Detail(
        brush: entry[1], editable: map.tiles.lastIndex(of: tile),
        pixels: decoded[tile]!)
    }
    return result
  }
}

/// Recomputed with the library index on edits, undo, and changes to room order.
struct ColorPreview {
  struct Room {
    let rows: [Ink]
    var details = [Int: String]()
    var brushes = [Int: Ink]()
  }
  let bank: [Ink]
  let objects: [String: Int]
  var rooms = [Int: Room]()
  var defaults = [Int: Ink]()

  init(_ game: GameColors, _ world: World, bytes: Data) throws {
    try ensureStudio(world.art.count == 72, "Color previews require a linked tile bank.")
    let bank = try GameColors.decode(bytes)
    self.bank = bank
    objects = game.profile.objects
    var offsets = [Int: Int]()
    var offset = 0
    for id in game.profile.detailRooms ?? [] {
      guard let r = world.rooms.first(where: { $0.id == id }) else {
        throw StudioError("Missing room for background details.")
      }
      offsets[id] = offset
      offset += r.columns * r.rows.count
    }
    try ensureStudio(game.details.keys.allSatisfy { $0 < offset }, "Detail outside room data.")
    for r in world.rooms {
      guard let id = r.id else { continue }
      let rule = game.profile.rooms[String(id)]
      let base = rule?.base ?? 0
      let indices = r.rows.indices.map { rule?.rows?[String($0)] ?? base }
      var preview = Room(rows: indices.map { bank[$0] })
      var counts = [Int: [Int]]()
      for (y, row) in r.rows.enumerated() {
        for (x, cell) in row.enumerated() {
          let brush = Int(String(cell), radix: 32) ?? 0
          let pos = y * r.columns + x
          var tile = brush
          if let start = offsets[id], let detail = game.details[start + pos], detail.brush == brush
          {
            if let edited = detail.editable {
              preview.details[pos] = world.art[edited]
              tile = edited
            } else {
              preview.details[pos] = detail.pixels
              continue
            }
          }
          counts[tile, default: Array(repeating: 0, count: 8)][indices[y]] += 1
        }
      }
      for (tile, usage) in counts {
        let number = usage.indices.max { usage[$0] < usage[$1] } ?? base
        preview.brushes[tile] = bank[number]
        if defaults[tile] == nil { defaults[tile] = bank[number] }
      }
      rooms[id] = preview
    }
  }

  func ink(_ tile: Int, room id: Int) -> Ink {
    if let n = objects[String(tile)] { return bank[8 + n] }
    return rooms[id]?.brushes[tile] ?? defaults[tile] ?? rooms[id]?.rows.first ?? bank[0]
  }
}

extension Project {
  func ink(_ tile: Int) -> Ink {
    guard colorSource != nil, let colors = index.colors else { return .monochrome }
    return colors.ink(pose(tile)?.tiles.first ?? tile, room: level?.id ?? -1)
  }
}

struct TransparencyGrid: View {
  var size: CGFloat = 8
  var body: some View {
    Canvas { context, bounds in
      context.fill(Path(CGRect(origin: .zero, size: bounds)), with: .color(Color(white: 0.94)))
      for y in 0..<Int(ceil(bounds.height / size)) {
        for x in 0..<Int(ceil(bounds.width / size)) where (x + y).isMultiple(of: 2) {
          context.fill(
            Path(CGRect(x: CGFloat(x) * size, y: CGFloat(y) * size, width: size, height: size)),
            with: .color(Color(white: 0.82)))
        }
      }
    }.accessibilityHidden(true).allowsHitTesting(false)
  }
}
