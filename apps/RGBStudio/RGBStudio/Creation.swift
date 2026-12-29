// SPDX-License-Identifier: MIT
import SwiftUI
import UniformTypeIdentifiers

/// Single images live outside the shared tile bank. Drawing a new sprite must never
/// overwrite a room brush, animation frame or custom tile used by a game's renderer.
struct SingleSprite: Codable, Identifiable {
  let id: String
  var name: String
  let width, height: Int
  var pixels: String
  var key: String { "picture:" + id }
  var dimensions: String { "\(width) × \(height)" }
  var shades: [Int] { pixels.utf8.map { Int($0) - 48 } }
  static func allowed(_ width: Int, _ height: Int) -> Bool {
    (8...80).contains(width) && (8...144).contains(height) && width % 8 == 0
      && height % 8 == 0 && width * height <= 40 * 64
  }

  func sheet() -> SheetInput.Grid {
    let data = Array(pixels.utf8)
    var cells = [String]()
    for y in stride(from: 0, to: height, by: 8) {
      for x in stride(from: 0, to: width, by: 8) {
        var cell = [UInt8]()
        for row in y..<(y + 8) {
          let offset = row * width + x
          cell += data[offset..<(offset + 8)]
        }
        cells.append(String(decoding: cell, as: UTF8.self))
      }
    }
    return .init(columns: width / 8, rows: height / 8, cells: cells)
  }
}

struct SpriteBook: Codable {
  static let empty = Data(#"{"sprites":[],"version":1}"#.utf8)
  var version = 1
  var sprites = [SingleSprite]()

  static func read(_ data: Data) throws -> Self {
    let book = try JSONDecoder().decode(Self.self, from: data)
    try book.validate()
    return book
  }
  func validate() throws {
    try ensureStudio(version == 1 && sprites.count <= 1024, "Unsupported or full sprite library.")
    var names = Set<String>()
    var ids = Set<String>()
    for s in sprites {
      try ensureStudio(
        UUID(uuidString: s.id) != nil && ids.insert(s.id).inserted
          && SingleSprite.allowed(s.width, s.height) && s.pixels.utf8.count == s.width * s.height
          && s.pixels.utf8.allSatisfy { (48...51).contains($0) },
        "Invalid sprite ID, dimensions or pixels.")
      try ensureStudio(
        (1...80).contains(s.name.utf8.count) && !s.name.contains("/")
          && s.name == s.name.trimmingCharacters(in: .whitespacesAndNewlines)
          && s.name.rangeOfCharacter(from: .controlCharacters) == nil
          && names.insert(s.name.lowercased()).inserted,
        "Choose a unique sprite name of up to 80 bytes without slashes.")
    }
  }
  func encoded() throws -> Data {
    try validate()
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    return try encoder.encode(self)
  }
}

extension Project {
  var picture: SingleSprite? {
    guard nav.selected.hasPrefix("picture:") else { return nil }
    return index.pictures[nav.selected]
  }
  func spriteBook() throws -> SpriteBook {
    guard let data = files[spriteSource] else { throw StudioError("Open an Objects project.") }
    return try SpriteBook.read(data)
  }
  func newPicture(
    _ name: String, _ width: Int, _ height: Int, _ parent: String,
    copying source: SingleSprite? = nil
  ) throws {
    try ensureStudio(SingleSprite.allowed(width, height), "Choose a valid size in 8-pixel steps.")
    var book = try spriteBook()
    let item = SingleSprite(
      id: UUID().uuidString, name: name, width: width, height: height,
      pixels: source?.pixels ?? String(repeating: "0", count: width * height))
    book.sprites.append(item)
    var edits = [spriteSource: try book.encoded()]
    if !parent.isEmpty {
      var org = try librarySettings()
      try ensureStudio(org.folders.contains { $0.section == "Sprites" && $0.id == parent })
      org.membership[item.key] = parent
      edits[settingsFile] = try settingsData(nil, org)
    }
    try apply(change(source == nil ? "New Sprite" : "Duplicate Sprite", edits))
    reveal(item.key)
  }
  func modifyPicture(_ entry: LibraryEntry, _ name: String?) throws {
    var book = try spriteBook()
    guard let i = book.sprites.firstIndex(where: { $0.id == entry.key }) else {
      throw StudioError("Sprite no longer exists.")
    }
    if let name {
      book.sprites[i].name = name
      try apply(change("Rename Sprite", [spriteSource: try book.encoded()]))
    } else {
      book.sprites.remove(at: i)
      var org = try librarySettings()
      org.membership.removeValue(forKey: entry.id)
      pending = try change(
        "Delete " + entry.name,
        [spriteSource: try book.encoded(), settingsFile: try settingsData(nil, org)],
        details: "Remove this image from Sprites. Copies in game tiles are unchanged.")
    }
  }
  func paintPicture(_ image: SingleSprite, _ points: [[Int]]) throws -> ChangeSet {
    var book = try spriteBook()
    guard let i = book.sprites.firstIndex(where: { $0.id == image.id }) else {
      throw StudioError("Choose a sprite.")
    }
    var bytes = Array(book.sprites[i].pixels.utf8)
    var seen = Set<Int>()
    for pair in points {
      try ensureStudio(
        pair.count == 2 && bytes.indices.contains(pair[0])
          && (0...3).contains(pair[1]) && seen.insert(pair[0]).inserted)
      bytes[pair[0]] = UInt8(48 + pair[1])
    }
    book.sprites[i].pixels = String(decoding: bytes, as: UTF8.self)
    var patch = try change("Draw on " + image.name, [spriteSource: try book.encoded()])
    patch.scope = ProposalScope(selection: image.key, locked: false)
    patch.art = tile
    return patch
  }
}

struct PictureInspector: View {
  @ObservedObject var p: Project
  let image: SingleSprite
  @State private var input: SheetInput?
  var body: some View {
    Text("Single sprite · " + image.dimensions + " px").font(.headline)
    SpriteImage(colors: image.shades, columns: image.width).frame(maxWidth: 152, maxHeight: 152)
    Button("Export Sprite as PNG…") {
      p.handle {
        let data = try p.exportFrame()
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.png]
        panel.nameFieldStringValue = image.name + ".png"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        try PrivateFiles.write(data, at: url)
        p.status = "Exported " + url.lastPathComponent
      }
    }
    Button("Copy to Game Tiles…") {
      input = SheetInput(grid: image.sheet(), name: image.name, parent: "")
    }.sheet(item: $input) { SheetEditor(p: p, input: $0) }
    Text(
      "Copy selected 8 × 8 cells into the game’s tile bank. Later edits to this image leave those copies unchanged."
    ).font(.caption).foregroundStyle(.secondary)
  }
}

/// Each axis is padded to at least one screen. Large rooms use the full
/// background, up to 32 × 32 tiles, and scroll in one-tile steps.
struct RoomSize: Codable, Equatable {
  var width = 20, height = 18
  static let presets = [(12, 10), (20, 18), (28, 18), (32, 32)]
  static let guidance = "Use 3–32 tiles per side, including the walls."
  static func allowed(_ w: Int, _ h: Int) -> Bool {
    (3...32).contains(w) && (3...32).contains(h)
  }
  var stride: Int { max(20, width) }
  var scrolls: Bool { width > 20 || height > 18 }
  var padded: Bool { width < 20 || height < 18 }
  var label: String { "\(width) × \(height) tiles" }
  func contains(_ index: Int) -> Bool {
    index >= 0 && index % stride < width && index / stride < height
  }
  func permits(_ point: [Int]) -> Bool {
    guard point.count == 2, contains(point[0]) else { return false }
    let x = point[0] % stride
    let y = point[0] / stride
    return (x > 0 && y > 0 && x < width - 1 && y < height - 1) || [1, 7].contains(point[1])
  }
  func fits(_ level: Level) -> Bool {
    guard level.columns == stride, level.rows.count == max(18, height) else { return false }
    for (y, row) in level.rows.enumerated() {
      let start = y >= height - 1 ? 0 : width - 1
      if !row.dropFirst(start).allSatisfy({ $0 == "1" || $0 == "7" }) { return false }
    }
    return true
  }
}

extension Project {
  func roomSize(_ r: Level) -> RoomSize {
    guard let id = r.id else { return r.mapSize }
    return index.sizes[id] ?? r.mapSize
  }
  func newRoom(_ name: String, _ width: Int, _ height: Int, _ parent: String) throws {
    try ensureStudio(RoomSize.allowed(width, height), RoomSize.guidance)
    guard let next = world?.nextID else { throw StudioError("Open an Objects project.") }
    let id = "room:\(next)"
    let edit = try libraryChange(
      "New Room", "room",
      ["name": name, "width": width, "height": height], file: (id, parent))
    try apply(edit)
    nav.mode = .room
    nav.tool = .select
    reveal(id)
    if let spawn = level?.spawn { cell = spawn[1] * max(width, 20) + spawn[0] }
  }
}

/// Only pristine source files from the original Objects starter may be
/// replaced. A custom runtime always needs its own camera integration.
enum ScrollingSupport {
  case ready, upgrade, custom
  static let unavailable =
    "This project has a custom or older runtime. Use up to 20 × 18 tiles here, or start a new Objects game for scrolling."
  static let compiler = "tools/rom/src/studio.rs"
  static let sdk = "crates/rgb-game/src/lib.rs"
  static let game = "src/game.rs"
  static let originals = [
    game: "a113c03957ff0270eb0f85889be7ecf2912bc93555efa4c7f20cb8a077c5fa2a",
    compiler: "e87b6eba0792c6b7b38a49e7204bc8279758d318f789117f986e5bcb39230d2e",
    sdk: "4ffbdb9056d69f1a84daaed4fce16c2566bc39550a21cd0e0ae49de5a2929c4e",
  ]
  static func replacement() throws -> [String: Data] {
    guard let resources = Bundle.main.resourceURL else { throw StudioError(unavailable) }
    var result = [String: Data]()
    for (key, resource) in [
      (game, "objects-game.rs"), (compiler, "objects-compiler/src/studio.rs"),
      (sdk, "objects-display.rs"),
    ] {
      result[key] = try SourceFile.read(resource, in: resources).bytes
    }
    return result
  }
}
extension Project {
  var scrollingSupport: ScrollingSupport {
    if text(ScrollingSupport.game).contains("const SCROLLING: bool ="),
      text(ScrollingSupport.compiler).contains("struct Layout {"),
      text(ScrollingSupport.sdk).contains("pub fn scroll_background(")
    {
      return .ready
    }
    if ScrollingSupport.originals.allSatisfy({ files[$0.key]?.fingerprint == $0.value }) {
      return .upgrade
    }
    return .custom
  }
}

struct CreationRequest: Identifiable {
  let id = UUID()
  let room: Bool
  let parent: String
}

struct NewAsset: View {
  @ObservedObject var p: Project
  let request: CreationRequest
  @State private var name = ""
  @State private var width = ""
  @State private var height = ""
  @State private var message = ""
  @FocusState private var naming: Bool
  @Environment(\.dismiss) private var dismiss
  private var room: Bool { request.room }
  private var units: String { room ? "tiles" : "px" }
  private var clean: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
  private var size: (Int, Int)? {
    guard let w = Int(width), let h = Int(height),
      room ? RoomSize.allowed(w, h) : SingleSprite.allowed(w, h)
    else { return nil }
    return (w, h)
  }
  private var scrolling: Bool {
    guard room, let (w, h) = size else { return false }
    return RoomSize(width: w, height: h).scrolls
  }
  private func set(_ w: Int, _ h: Int) {
    width = String(w)
    height = String(h)
  }
  private func submit() {
    guard let (w, h) = size, !clean.isEmpty else { return }
    do {
      if room {
        try p.newRoom(clean, w, h, request.parent)
      } else {
        try p.newPicture(clean, w, h, request.parent)
      }
      dismiss()
    } catch { message = error.localizedDescription }
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Label(room ? "New Room" : "New Sprite", systemImage: room ? "square.grid.3x3" : "photo")
        .font(.title2.bold())
      TextField("Name", text: $name, prompt: Text(room ? "Room name" : "Sprite name"))
        .textFieldStyle(.roundedBorder).focused($naming)
      HStack(spacing: 12) {
        dimension("Width", $width)
        Text("×").foregroundStyle(.secondary).padding(.top, 16)
        dimension("Height", $height)
        Text(units).foregroundStyle(.secondary).padding(.top, 16)
        Spacer()
        if let (w, h) = size {
          let u = 62.0 / Double(max(w, h))
          Rectangle().fill(Color.accentColor.opacity(0.12))
            .overlay { Rectangle().strokeBorder(Color.accentColor) }
            .frame(width: u * Double(w), height: u * Double(h))
            .frame(width: 68, height: 64).accessibilityHidden(true)
        }
      }
      HStack {
        if room {
          ForEach(RoomSize.presets.indices, id: \.self) { i in
            let pair = RoomSize.presets[i]
            Button("\(pair.0) × \(pair.1)") { set(pair.0, pair.1) }
          }
        } else {
          Button("8 × 8") { set(8, 8) }
          Button("8 × 16") { set(8, 16) }
          Button("16 × 16") { set(16, 16) }
          Button("32 × 32") { set(32, 32) }
        }
      }.controlSize(.small)
      if let (w, h) = size {
        Text(
          room
            ? "\(w*8) × \(h*8) pixels · includes border walls"
            : "One image · \(w/8 * (h/8)) hardware tiles"
        )
        .foregroundStyle(.secondary)
      } else {
        Text(
          room ? RoomSize.guidance : "Use multiples of 8 up to 80 × 144 pixels and 40 tiles total."
        )
        .foregroundStyle(.orange)
      }
      if room && p.settings.actorsLocked {
        Text("Turn off Lock actors in the room editor to add rooms.").font(.caption)
          .foregroundStyle(.orange)
      } else if scrolling {
        switch p.scrollingSupport {
        case .ready:
          Text("The camera follows the player within a 20 × 18 viewport.").font(.caption)
        case .upgrade:
          Text(
            "Creating this room also updates the unmodified Objects starter, map compiler and display code in this draft. Undo restores the previous files."
          ).font(.caption)
        case .custom:
          Text(ScrollingSupport.unavailable).font(.caption).foregroundStyle(.orange)
        }
      }
      if !message.isEmpty { Text(message).foregroundStyle(.orange) }
      HStack {
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button(room ? "Create Room" : "Create Sprite", action: submit)
          .keyboardShortcut(.defaultAction).disabled(
            size == nil || clean.isEmpty || (room && p.settings.actorsLocked)
              || (scrolling && p.scrollingSupport == .custom))
      }
    }.padding(22).frame(width: 400)
      .onAppear {
        let used = Set(
          p.index.entries.values.filter { $0.group == (room ? "Rooms" : "Sprites") }.map {
            $0.name.lowercased()
          })
        var n = room ? (p.world?.rooms.count ?? 0) + 1 : 1
        let prefix = room ? "Room " : "Sprite "
        while used.contains((prefix + String(n)).lowercased()) { n += 1 }
        name = prefix + String(n)
        set(room ? 20 : 16, room ? 18 : 16)
        naming = true
      }
      .onChange(of: [name, width, height]) { message = "" }
  }
  private func dimension(_ title: String, _ value: Binding<String>) -> some View {
    VStack(alignment: .leading, spacing: 4) {
      Text(title).font(.caption)
      TextField(title, text: value).textFieldStyle(.roundedBorder).frame(width: 88)
        .accessibilityLabel(title + " in " + units)
    }
  }
}
