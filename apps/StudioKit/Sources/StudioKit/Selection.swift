// SPDX-License-Identifier: MIT
import AppKit
import CryptoKit
import Foundation

struct StudioError: LocalizedError {
  let message: String
  init(_ message: String) { self.message = message }
  var errorDescription: String? { message }
}

extension Data {
  var fingerprint: String { SHA256.hash(data: self).map { String(format: "%02x", $0) }.joined() }
}

func ensureStudio(_ condition: Bool, _ hint: String = "Selection changed. Select it again.") throws
{
  if !condition { throw StudioError(hint) }
}

struct SourceFile: Equatable {
  let bytes: Data
  let inode: UInt64
  let device: Int32

  static func read(_ name: String, in root: URL, limit: Int = 1_048_576) throws -> Self {
    try ensureStudio(
      !name.contains("\0") && !name.contains("\\")
        && name.split(separator: "/", omittingEmptySubsequences: false).allSatisfy {
          !$0.isEmpty && $0 != "." && $0 != ".."
        },
      "Choose a relative project file.")
    let dir = open(root.path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
    guard dir >= 0 else { throw StudioError("Project folder is unavailable.") }
    defer { close(dir) }
    let fd = openat(dir, name, O_RDONLY | O_CLOEXEC | O_NOFOLLOW_ANY | O_NONBLOCK)
    guard fd >= 0 else { throw StudioError("Missing or linked file \(name).") }
    let f = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
    var st = stat()
    try ensureStudio(
      fstat(fd, &st) == 0 && st.st_mode & S_IFMT == S_IFREG && st.st_nlink == 1 && st.st_size >= 0
        && st.st_size <= limit, "Unsafe file type, size or link.")
    let data = try f.read(upToCount: limit + 1) ?? Data()
    try ensureStudio(data.count == st.st_size)
    return Self(bytes: data, inode: st.st_ino, device: st.st_dev)
  }
}

struct Observation: Codable {
  struct Field: Codable {
    let type: String
    let value: Int
    enum CodingKeys: String, CodingKey { case type, value }
    init(from decoder: Decoder) throws {
      let c = try decoder.container(keyedBy: CodingKeys.self)
      type = try c.decode(String.self, forKey: .type)
      if type == "bool" {
        value = try c.decode(Bool.self, forKey: .value) ? 1 : 0
      } else {
        value = try c.decode(Int.self, forKey: .value)
      }
    }
    func encode(to encoder: Encoder) throws {
      var c = encoder.container(keyedBy: CodingKeys.self)
      try c.encode(type, forKey: .type)
      if type == "bool" {
        try c.encode(value == 1, forKey: .value)
      } else {
        try c.encode(value, forKey: .value)
      }
    }
    var text: String { type == "bool" ? String(value != 0) : String(value) }
  }
  struct Published: Codable {
    let available: Bool
    let gameUpdate: Int?
    let objects: [String: [String: Field]]?
    enum CodingKeys: String, CodingKey {
      case available, objects
      case gameUpdate = "game_update"
    }
    init(available: Bool, game_update gameUpdate: Int?, objects: [String: [String: Field]]?) {
      self.available = available
      self.gameUpdate = gameUpdate
      self.objects = objects
    }
  }
  let version: Int
  let session, run, engine, rom: String
  let descriptor: String?
  let frame, first, cycle: UInt64
  let buttons: UInt8
  let game: Published
  func sameRun(as other: Observation) -> Bool {
    session == other.session && run == other.run && engine == other.engine && rom == other.rom
      && descriptor == other.descriptor
  }
  func field(_ key: String) -> Field? {
    let path = key.components(separatedBy: ".")
    guard game.available, path.count == 2 else { return nil }
    return game.objects?[path[0]]?[path[1]]
  }
}

struct Capture: Codable {
  let state: Observation
  let rgb: Data
  var image: CGImage? {
    guard rgb.count == 160 * 144 * 3, let provider = CGDataProvider(data: rgb as CFData) else {
      return nil
    }
    return CGImage(
      width: 160, height: 144, bitsPerComponent: 8, bitsPerPixel: 24, bytesPerRow: 480,
      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGBitmapInfo(rawValue: 0),
      provider: provider,
      decode: nil, shouldInterpolate: false, intent: .defaultIntent)
  }
  var png: Data? {
    image.flatMap { NSBitmapImageRep(cgImage: $0).representation(using: .png, properties: [:]) }
  }
  static func pixel(_ p: CGPoint, in size: CGSize) -> CGPoint? {
    guard size.width > 0, size.height > 0, p.x >= 0, p.y >= 0, p.x < size.width, p.y < size.height
    else { return nil }
    return CGPoint(x: floor(p.x * 160 / size.width), y: floor(p.y * 144 / size.height))
  }
}

struct SourceLink: Codable, Hashable {
  let file, symbol, anchor: String
}

// The rule editor and Pocket must offer the same complete authored block.
// Require the conventional rustfmt layout. An uncertain boundary is not a selection.
func ruleRange(_ lines: [String], anchor: String) throws -> Range<Int> {
  let matches = lines.indices.filter { lines[$0].contains(anchor) }
  guard !anchor.isEmpty, matches.count == 1, let start = matches.first,
    let name = lines[start].range(of: "fn "),
    ["", "pub", "pub(super)", "pub(crate)"].contains(
      lines[start][..<name.lowerBound].trimmingCharacters(in: .whitespaces)),
    !lines[start].contains("}")
  else { throw StudioError("Choose a unique Rust rule function.") }
  let indent = lines[start].prefix(while: { $0.isWhitespace })
  for index in (start + 1)..<min(lines.count, start + 128) {
    if lines[index] == indent + "}" {
      let range = start..<(index + 1)
      guard lines[range].joined(separator: "\n").utf8.count <= 16_384 else { break }
      return range
    }
    if lines[index].contains("fn ") && lines[index].prefix(while: { $0.isWhitespace }) == indent {
      break
    }
  }
  throw StudioError("Choose a complete rule with a closing brace on its own line.")
}

struct PickTarget: Codable, Identifiable {
  let id, name, room, layer: String
  let order, x, y, w, h: Int
  let column, row, lifetime: String?
  let scale: Int?
  let fields: [String]
  let links: [SourceLink]
  var roomField: String?
  var roomCode: Int?
  var placement: Int?
  var ruleSummary: String?
  var instanceID, objectID: String?
  var mapColumns, mapRows: Int?

  static func watch(_ bit: Int, states: [Observation], endingAt selected: Observation) -> [String] {
    guard (0..<8).contains(bit) else { return [] }
    let first = max(selected.first, selected.frame > 15 ? selected.frame - 15 : 1)
    guard first <= selected.frame else { return [] }
    return (first...selected.frame).map { n in
      guard let state = states.first(where: { $0.frame == n && $0.sameRun(as: selected) }),
        let power = state.field("game.power")?.value
      else { return "Frame \(n) · unavailable" }
      return "Frame \(n) · Lamp \(bit+1) " + (power & (1 << bit) == 0 ? "off" : "on")
    }
  }
  func bounds(_ state: Observation) -> CGRect? {
    guard state.game.available, (1...160).contains(w), (1...144).contains(h),
      (0...256).contains(x), (0...256).contains(y),
      fields.allSatisfy({ state.field($0) != nil }),
      lifetime.map({ state.field($0) != nil }) ?? true
    else { return nil }
    if let roomField {
      guard let roomCode, state.field(roomField)?.value == roomCode else { return nil }
    }
    var px = x
    var py = y
    if column != nil || row != nil {
      guard let col = column, let row, let scale, (1...16).contains(scale),
        let a = state.field(col)?.value, let b = state.field(row)?.value,
        (0...159).contains(a), (0...143).contains(b)
      else { return nil }
      px += a * scale
      py += b * scale
    }
    if mapColumns != nil || mapRows != nil {
      guard let columns = mapColumns, let rows = mapRows,
        (20...32).contains(columns), (18...32).contains(rows),
        let playerX = state.field("game.column")?.value,
        let playerY = state.field("game.row")?.value,
        (0..<columns).contains(playerX), (0..<rows).contains(playerY)
      else { return nil }
      px -= min(max(0, playerX - 10), columns - 20) * 8
      py -= min(max(0, playerY - 9), rows - 18) * 8
    }
    guard px >= 0, py >= 0, px + w <= 160, py + h <= 144 else { return nil }
    return CGRect(x: px, y: py, width: w, height: h)
  }
  func summary(_ state: Observation) -> String {
    let values = fields.compactMap { key in state.field(key).map { "\(key) = \($0.text)" } }
    return ([room, layer, name] + values + [ruleSummary].compactMap { $0 }).joined(separator: " · ")
  }
  func trace(_ states: [Observation], endingAt selected: Observation) -> [String] {
    // Walk back from the selection. A reused slot in an older lifetime must
    // never displace the history of the object the author actually picked.
    guard states.last?.cycle == selected.cycle else { return [] }
    var output: [String] = []
    var next = selected.frame
    for state in states.reversed() {
      guard state.sameRun(as: selected), state.frame == next,
        lifetime.map({ state.field($0)?.value == selected.field($0)?.value }) ?? true,
        let rect = bounds(state)
      else { break }
      output.append(
        "Frame \(next)  (\(Int(rect.minX)), \(Int(rect.minY)))  \(summary(state))  input \(state.buttons)"
      )
      guard next > 1 else { break }
      next -= 1
    }
    return output.reversed()
  }
}

struct BuildMap {
  struct Receipt: Codable {
    let version: Int
    let manifest, revision, descriptor, rom: String
  }
  struct Manifest: Codable {
    let version: Int
    let revision, descriptor, rom: String
    let targets: [PickTarget]
  }
  let receipt: Receipt
  let liveID: UUID?
  let source: URL
  let inputs: [String: String]
  let targets: [PickTarget]

  // This root must come from the author's folder grant or our private build registry.
  // A cartridge cannot supply paths or discover a folder by itself.
  init(authorized root: URL, for state: Observation) throws {
    let decoder = JSONDecoder()
    let receipt = try decoder.decode(
      Receipt.self, from: SourceFile.read("receipt.json", in: root).bytes)
    let raw = try SourceFile.read("selection.json", in: root).bytes
    let index = try SourceFile.read("inputs.json", in: root).bytes
    let map = try decoder.decode(Manifest.self, from: raw)
    try ensureStudio(
      receipt.version == 1 && state.version == 1 && map.version == 1 && state.rom == receipt.rom
        && state.descriptor == receipt.descriptor && receipt.manifest == raw.fingerprint
        && receipt.revision == index.fingerprint && map.revision == receipt.revision
        && map.rom == state.rom && map.descriptor == state.descriptor && map.targets.count <= 24 * 9
        && Set(map.targets.map(\.id)).count == map.targets.count,
      "Build mismatch. Rebuild to enable object links.")
    liveID =
      root.deletingLastPathComponent().path == PrivateFiles.base.appendingPathComponent("Live").path
      ? UUID(uuidString: root.lastPathComponent) : nil
    self.receipt = receipt
    self.inputs = try decoder.decode([String: String].self, from: index)
    source = root.appendingPathComponent("snapshot")
    targets = map.targets.filter { $0.bounds(state) != nil }.sorted {
      $0.order == $1.order ? $0.id < $1.id : $0.order > $1.order
    }
  }
  func excerpt(_ link: SourceLink) throws -> String {
    try ensureStudio(targets.contains { $0.links.contains(link) } && !link.anchor.isEmpty)
    let bytes = try SourceFile.read(link.file, in: source).bytes
    try ensureStudio(
      inputs[link.file] == bytes.fingerprint, "Source changed. Rebuild before sharing.")
    let lines = String(decoding: bytes, as: UTF8.self).components(separatedBy: "\n")
    if link.file == "src/rules.rs" {
      return try lines[ruleRange(lines, anchor: link.anchor)].joined(separator: "\n")
    }
    let matches = lines.indices.filter { lines[$0].contains(link.anchor) }
    guard matches.count == 1, let n = matches.first else {
      throw StudioError("Select a unique source symbol.")
    }
    return lines[max(0, n - 2)..<min(lines.count, n + 19)].joined(separator: "\n")
  }
}
