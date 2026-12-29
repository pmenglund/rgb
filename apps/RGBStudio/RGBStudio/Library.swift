// SPDX-License-Identifier: MIT
import SwiftUI

struct ObjectFields: Codable {
  var need, give, interval: Int?
  var text, locked: String?
  var values: [String: Any] {
    var fields = [String: Any]()
    fields["need"] = need
    fields["give"] = give
    fields["interval"] = interval
    fields["text"] = text
    fields["locked"] = locked
    return fields
  }
}
struct ObjectDefinition: Decodable, Identifiable {
  let id, name, kind, sprite: String
  let defaults: ObjectFields
}
struct SpriteSheet: Codable, Identifiable {
  let id, name: String
  let columns, rows: Int
}
struct NamedSprite: Codable, Identifiable {
  let id, name, sheet, role: String
  let tile: Int
  let cells: [Int]
  var isStatic: Bool { role == "tiles" && cells.count == 2 && cells.first == cells.last }
  var tiles: Range<Int> { tile..<(tile + cells.count) }
}
struct Placement: Identifiable {
  let id: String
  let room, slot: Int
  let label: String
  let actor: Level.Actor
}
struct LibraryFolder: Codable, Identifiable {
  let id, section: String
  var name, parent: String
}
struct LibrarySettings: Codable {
  var version = 1
  var folders = [LibraryFolder]()
  var membership = [String: String]()
  var labels = [String: String]()
  var roomSizes: [String: RoomSize]?
  var positions = [String: [Int]]()
  enum FlagField: String, Codable {
    case power = "game.power"
    case flags = "game.flags"
  }
  var flagField: FlagField?
  var flagPath: String { (flagField ?? .power).rawValue }
  func observedFlags(_ state: Observation?) -> Int? { state?.field(flagPath)?.value }

  func label(_ bit: Int) -> String { labels[String(bit)] ?? "Lamp \(bit+1)" }
  func validate() throws {
    try ensureStudio(
      version == 1 && folders.count <= 1024,
      "Unsupported library settings. Existing settings are protected.")
    try ensureStudio(
      roomSizes?.values.allSatisfy { RoomSize.allowed($0.width, $0.height) } ?? true,
      "Invalid room dimensions.")
    var map = [String: LibraryFolder]()
    var names = Set<[String]>()
    for f in folders {
      try ensureStudio(
        !f.id.isEmpty && !f.id.contains(":") && map[f.id] == nil
          && LibraryIndex.groups.contains(f.section)
          && !f.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
          && !f.name.contains("/")
          && names.insert([f.section, f.parent, f.name.lowercased()]).inserted,
        "Use a unique sibling folder name and a valid section.")
      map[f.id] = f
    }
    for f in folders {
      var parent = f.parent
      var seen = Set<String>()
      while !parent.isEmpty {
        guard let ancestor = map[parent], ancestor.section == f.section,
          seen.insert(parent).inserted
        else {
          throw StudioError("Folders must stay in one section and cannot contain themselves.")
        }
        parent = ancestor.parent
      }
    }
    try ensureStudio(
      positions.values.allSatisfy { $0.count == 2 && $0.allSatisfy { (0...20000).contains($0) } },
      "Invalid room layout.")
  }
  mutating func remove(_ id: String) throws {
    guard let folder = folders.first(where: { $0.id == id }) else {
      throw StudioError("Missing folder.")
    }
    folders.removeAll { $0.id == id }
    for i in folders.indices where folders[i].parent == id { folders[i].parent = folder.parent }
    for (key, value) in membership where value == id { membership[key] = folder.parent }
    try validate()
  }
}

struct LibraryNavigation {
  enum Mode { case room, world, dialogue, editor }
  enum Tool: String, CaseIterable {
    case select = "Select"
    case place = "Place"
    case paint = "Paint"
    case erase = "Erase"
  }
  var selected = "", roomID: Int?, placement: String?, pinned: String?, copyID: String?
  var peers = Set<String>()
  var tool = Tool.select
  var mode = Mode.room
  var history = [(String, Int?, Double, Mode, Int)]()
  var search = "", closed = Set<String>(), expanded = Set<String>(), scroll = [String: String]()
  var reveal: String?
  var filteredClosed = Set<String>()
  var top: String?
  func isClosed(_ group: String) -> Bool {
    (search.isEmpty ? closed : filteredClosed).contains(group)
  }
  mutating func disclose(_ key: String, _ open: Bool? = nil) {
    if LibraryIndex.groups.contains(key) {
      let show = open ?? isClosed(key)
      if !search.isEmpty {
        if show { filteredClosed.remove(key) } else { filteredClosed.insert(key) }
        return
      }
      if show { closed.remove(key) } else { closed.insert(key) }
      reveal = show ? scroll[key] ?? key : key
    } else if search.isEmpty {
      if open ?? !expanded.contains(key) { expanded.insert(key) } else { expanded.remove(key) }
    }
  }
  var brush = 0
  var starts = true, patrols = true, portals = true, links = true
  var focusField: String?
  struct Preferences: Codable {
    var closed, expanded: Set<String>
    var scroll: [String: String]
    var selected: String?
    var roomID: Int?
    var top: String?
  }
  static func key(_ root: URL) -> String {
    "RGB.Library." + Data(root.standardizedFileURL.path.utf8).fingerprint
  }
  mutating func restore(_ root: URL) {
    if let data = UserDefaults.standard.data(forKey: Self.key(root)),
      let v = try? JSONDecoder().decode(Preferences.self, from: data)
    {
      closed = v.closed
      expanded = v.expanded
      scroll = v.scroll
      selected = v.selected ?? ""
      roomID = v.roomID
      top = v.top
    }
  }
  func remember(_ root: URL) {
    UserDefaults.standard.set(
      try? JSONEncoder().encode(
        Preferences(
          closed: closed, expanded: expanded, scroll: scroll, selected: selected, roomID: roomID,
          top: top)),
      forKey: Self.key(root))
  }
}
struct LibraryEntry: Identifiable {
  let id, group, name, icon: String
  var parent = "", source = "", hint = "", terms = ""
  var artIndex: Int?
  var count = 0
  var kind: String { String(id.prefix(while: { $0 != ":" })) }
  var key: String { String(id.dropFirst(kind.count + 1)) }
  var movable: Bool { !["instance", "frame", "bank"].contains(kind) }
  var folder: Bool { kind == "folder" }
}
struct LibraryIndex {
  static let groups = ["Rooms", "Objects", "Sprites", "Code", "Variables", "Sounds", "Music"]
  var entries = [String: LibraryEntry]()
  var children = [String: [String]]()
  var paths = [String: String]()
  var uses = [String: [Placement]]()
  var placements = [String: Placement]()
  var sizes = [Int: RoomSize]()
  var pictures = [String: SingleSprite]()
  var handlers = [String: SourceLink]()
  var counts = [String: Int]()
  var colors: ColorPreview?
  var guides = [RoomGuides]()
  var warnings = [String]()
  var org = LibrarySettings()
  var protected = false
  var deletionBlocks = [String: String]()
  var terrainUses = [String: [Int: Int]]()
  @MainActor init(_ p: Project) {
    guard let w = p.world else { return }
    do { org = try p.librarySettings() } catch {
      protected = true
      warnings.append(error.localizedDescription)
    }
    let folders = Dictionary(uniqueKeysWithValues: org.folders.map { ($0.id, $0.section) })
    func add(_ e: LibraryEntry) {
      var row = e
      if !e.folder && e.movable, let dest = org.membership[e.id] {
        if dest.isEmpty || folders[dest] == e.group {
          row.parent = dest.isEmpty ? "" : "folder:" + dest
        } else {
          warnings.append("Unknown folder for " + e.name)
          row.parent = ""
        }
      }
      if row.parent.isEmpty { row.parent = e.group }
      children[row.parent, default: []].append(e.id)
      entries[e.id] = row
    }
    for f in org.folders {
      add(
        .init(
          id: "folder:" + f.id, group: f.section, name: f.name, icon: "folder",
          parent: f.parent.isEmpty ? "" : "folder:" + f.parent))
    }
    if let audio = p.audio {
      for s in audio.sounds {
        add(
          .init(
            id: "sound:" + s.id, group: "Sounds", name: s.name, icon: "waveform",
            hint: String(format: "%.2fs", Double(s.ticks) / 64)))
      }
      for s in audio.songs {
        add(
          .init(
            id: "song:" + s.id, group: "Music", name: s.name, icon: "music.note",
            hint: String(format: "%.1fs", Double(s.ticks) / 64)))
      }
    }
    let defs = Dictionary(uniqueKeysWithValues: (w.definitions ?? []).map { ($0.id, $0) })
    // A pose must match all four tiles in order. Other sprites preview their first frame.
    let artBySprite = Dictionary(
      uniqueKeysWithValues: (w.sprites ?? []).map { sprite in
        let pose = p.poses.firstIndex { $0.tiles.elementsEqual(sprite.tiles) }
        return (sprite.id, pose.map { 72 + $0 } ?? sprite.tile)
      })
    for (i, r) in w.rooms.enumerated() {
      let name = r.name ?? "Room"
      if let id = r.id, let size = org.roomSizes?[String(id)] {
        if size.fits(r) {
          sizes[id] = size
        } else {
          warnings.append(
            "Showing the full screen for " + name + " because its outer walls changed.")
        }
      }
      let roomKey = "room:\(r.id ?? i)"
      add(
        .init(
          id: roomKey, group: "Rooms", name: name, icon: i == 0 ? "house" : "square.grid.3x3",
          hint: r.scripted ? "Scripted" : "\(r.objects?.count ?? 0)/8"))
      for (slot, a) in (r.objects ?? []).enumerated() {
        guard let id = a.id, let d = defs[a.definition ?? ""] else { continue }
        let label = "\(d.name) · \(a.x), \(a.y)"
        let use = Placement(id: id, room: i, slot: slot, label: "\(name) › \(label)", actor: a)
        placements[id] = use
        uses[d.id, default: []].append(use)
        add(
          .init(
            id: "instance:" + id, group: "Rooms", name: label, icon: "mappin", parent: roomKey,
            terms: "Instance " + d.kind, artIndex: artBySprite[d.sprite]))
      }
    }
    if let source = p.colorSource {
      do {
        let game = try source.get()
        colors = try ColorPreview(game, w, bytes: p.files[GameColors.file] ?? game.bankFile.bytes)
      } catch {
        warnings.append("Skipped \(GameColors.path). " + error.localizedDescription)
      }
    }
    // Rebuild guides with each library revision, including room reorders and undo.
    let roomSizes = sizes
    func bounds(_ level: Level) -> (Int, Int) {
      let size = roomSizes[level.id ?? -1] ?? level.mapSize
      return (size.width, size.height)
    }
    guides = w.rooms.enumerated().map { i, level in
      let (width, height) = bounds(level)
      return RoomGuides(level, room: i, world: w, width: width, height: height)
    }
    do {
      try p.guideFile?.get().apply(to: &guides, world: w, files: p.files, bounds: bounds)
    } catch {
      warnings.append("Skipped \(GuideFile.path). " + error.localizedDescription)
    }
    for d in w.definitions ?? [] {
      let n = d.kind == "player" ? w.rooms.count : uses[d.id]?.count ?? 0
      add(
        .init(
          id: "object:" + d.id, group: "Objects", name: d.name, icon: "cube",
          hint: n == 1 ? "1 use" : "\(n) uses",
          terms: "Object " + d.kind, artIndex: artBySprite[d.sprite]))
    }
    if let data = p.files[spriteSource], let book = try? SpriteBook.read(data) {
      for item in book.sprites {
        pictures[item.key] = item
        add(
          .init(
            id: item.key, group: "Sprites", name: item.name, icon: "photo",
            hint: "Drawing · " + item.dimensions, terms: "Single sprite"))
      }
    }
    for s in w.sheets ?? [] {
      add(.init(id: "sheet:" + s.id, group: "Sprites", name: s.name, icon: "square.grid.2x2"))
    }
    for s in w.sprites ?? [] {
      let name = w.sheets?.first { $0.id == s.sheet }?.name ?? ""
      let art = artBySprite[s.id]
      let hint =
        s.isStatic ? "8 × 8" : art.flatMap(p.pose) == nil ? "\(s.cells.count) fr" : "16 × 16"
      add(
        .init(
          id: "sprite:" + s.id, group: "Sprites", name: s.name, icon: "photo",
          parent: "sheet:" + s.sheet, source: name, hint: hint,
          terms: s.role + " " + (art.flatMap(p.pose)?.name ?? ""),
          artIndex: art))
    }
    // Give every unlisted pose a stable navigation target. Keep the sheet row for
    // a sprite whose four ordered tiles already represent the entire pose.
    for (i, pose) in p.poses.enumerated() where !artBySprite.values.contains(72 + i) {
      let related = w.sprites?.first { s in
        s.role == "player"
          && (pose.tiles.contains(where: s.tiles.contains)
            || pose.name.lowercased().hasPrefix("player ")
            || pose.name.lowercased().hasPrefix("walk "))
      }
      add(
        .init(
          id: "pose:\(i)", group: "Sprites", name: pose.name, icon: "photo",
          parent: related.map { "sheet:" + $0.sheet } ?? "", hint: "16 × 16", terms: "Pose",
          artIndex: 72 + i))
    }
    if !w.art.isEmpty {
      add(
        .init(id: "bank:raw", group: "Sprites", name: "Individual tiles", icon: "square.grid.2x2"))
      for n in w.art.indices {
        add(
          .init(
            id: "frame:\(n)", group: "Sprites", name: "Frame \(n)", icon: "square",
            parent: "bank:raw", hint: "8 × 8", artIndex: n))
      }
    }
    for path in p.rust {
      let lines = p.text(path).components(separatedBy: "\n")
      let functions = lines.filter { $0.contains("fn ") }.joined(separator: " ")
      add(
        .init(
          id: "file:" + path, group: "Code", name: (path as NSString).lastPathComponent,
          icon: "doc.plaintext", source: path, terms: functions))
      let links: [SourceLink]
      switch path {
      case rulesFile: links = RuleFunction.allCases.map(\.link)
      case "src/game.rs":
        var methods = ["step", "draw", "drone", "enter"]
        if p.rust.contains("src/video.rs") && !functions.contains("fn draw(") {
          methods.removeAll { $0 == "draw" }
        }
        if p.rust.contains("src/combat.rs") && !functions.contains("fn drone(") {
          methods.removeAll { $0 == "drone" }
        }
        if functions.contains("fn interact(") { methods.append("interact") }
        links = methods.map {
          SourceLink(file: path, symbol: "Room::" + $0, anchor: "fn " + $0 + "(")
        }
      case "src/video.rs" where functions.contains("fn draw("):
        links = [SourceLink(file: path, symbol: "Display::draw", anchor: "fn draw(")]
      case "src/combat.rs" where functions.contains("fn tick("):
        links = [SourceLink(file: path, symbol: "Combat::tick", anchor: "fn tick(")]
      case interactionFile:
        links = ["powered", "interact"].map {
          SourceLink(file: path, symbol: "Room::" + $0, anchor: "fn " + $0 + "(")
        }
      default: links = []
      }
      for link in links {
        let id = "handler:" + path + ":" + link.symbol
        guard (try? ruleRange(lines, anchor: link.anchor)) != nil else {
          warnings.append("Missing or ambiguous " + link.symbol)
          continue
        }
        handlers[id] = link
        add(
          .init(
            id: id, group: "Code", name: link.symbol, icon: "function", parent: "file:" + path,
            source: path))
      }
    }
    for bit in 0..<8 {
      add(
        .init(
          id: "flag:\(bit)", group: "Variables", name: org.label(bit), icon: "lightbulb",
          hint: org.flagField == .flags ? "Bit \(bit)" : "L\(bit+1)",
          terms: "Lamp \(bit+1) " + org.flagPath))
    }
    for d in w.definitions ?? [] {
      deletionBlocks["sprite:" + d.sprite] =
        "Shared artwork. Reassign every object using this sprite first."
      if d.kind == "player" {
        deletionBlocks["object:" + d.id] = "Every game needs a Player. Move its start in each room."
      } else if uses[d.id] != nil {
        deletionBlocks["object:" + d.id] = "Still in use. Remove or relink these placements first."
      }
    }
    let tileSprites = Dictionary(
      uniqueKeysWithValues: (w.sprites ?? []).flatMap { s in
        s.tiles.map { ($0, s.id) }
      })
    for (n, room) in w.rooms.enumerated() {
      for char in room.rows.joined() {
        if let tile = Int(String(char), radix: 32), let id = tileSprites[tile] {
          terrainUses[id, default: [:]][room.id ?? n, default: 0] += 1
          deletionBlocks["sprite:" + id] =
            "Replace the painted terrain cells before deleting this sprite."
        }
      }
    }
    for s in w.sprites ?? [] {
      deletionBlocks["sheet:" + s.sheet] = "Remove or reassign the sprites on this sheet first."
    }
    for use in placements.values {
      if let dest = use.actor.destination, dest != w.rooms[use.room].id {
        deletionBlocks["room:\(dest)"] = "Change incoming door destinations first."
      }
    }
    if w.rooms.count == 1 {
      deletionBlocks["room:\(w.rooms[0].id ?? 0)"] = "Keep at least one room."
    }
    for k in org.membership.keys where entries[k] == nil { warnings.append("Missing entry " + k) }
    for e in Array(entries.values) {
      var parts = [e.name]
      var parent = e.parent
      while let ancestor = entries[parent] {
        if e.movable && !e.folder { entries[parent]?.count += 1 }
        parts.insert(ancestor.name, at: 0)
        parent = ancestor.parent
      }
      paths[e.id] = ([e.group] + parts).joined(separator: " › ")
      if e.movable && !e.folder { counts[e.group, default: 0] += 1 }
    }
  }
  func matches(_ e: LibraryEntry, _ search: String) -> Bool {
    [paths[e.id] ?? "", e.terms, e.source].joined(separator: " ").localizedCaseInsensitiveContains(
      search)
  }
  func rows(_ group: String, _ nav: LibraryNavigation) -> [(LibraryEntry, Int)] {
    if nav.isClosed(group) { return [] }
    if !nav.search.isEmpty {
      return entries.values.filter { $0.group == group && matches($0, nav.search) }.sorted {
        $0.name < $1.name
      }.map { ($0, 0) }
    }
    var result = [(LibraryEntry, Int)]()
    func append(_ key: String, _ depth: Int) {
      for id in children[key] ?? [] {
        guard let e = entries[id] else { continue }
        result.append((e, depth))
        if nav.expanded.contains(id) { append(id, depth + 1) }
      }
    }
    append(group, 0)
    return result
  }
}

struct ProposalScope {
  var selection: String
  var locked: Bool
  var tile: Int?
  var source: String?
  @MainActor func validate(_ p: Project) throws {
    try ensureStudio(
      selection == p.nav.selected && (!locked || !p.settings.actorsLocked)
        && (tile == nil || tile == p.tile) && (source == nil || source == p.source),
      "Selection or permissions changed. Preview again.")
  }
}
extension Project {
  var linked: Bool { world?.version == 3 }
  var index: LibraryIndex {
    if let (r, i) = cachedIndex, r == revision { return i }
    let i = LibraryIndex(self)
    cachedIndex = (revision, i)
    return i
  }
  var selection: LibraryEntry? { index.entries[nav.selected] }
  var selectedUse: Placement? {
    selection.flatMap { $0.kind == "instance" ? index.placements[$0.key] : nil }
  }
  var definition: ObjectDefinition? {
    let id = selectedUse?.actor.definition ?? (selection?.kind == "object" ? selection?.key : nil)
    return world?.definitions?.first { $0.id == id }
  }
  func librarySettings() throws -> LibrarySettings {
    guard let data = files[settingsFile] else { return LibrarySettings() }
    struct Envelope: Decodable {
      let version: Int
      let library: LibrarySettings?
    }
    let envelope = try JSONDecoder().decode(Envelope.self, from: data)
    _ = try JSONDecoder().decode(Presets.self, from: data)
    try ensureStudio(envelope.version == 1, "Newer settings are read-only.")
    let org = envelope.library ?? LibrarySettings()
    try org.validate()
    return org
  }
  func settingsData(_ preset: Presets? = nil, _ org: LibrarySettings? = nil) throws -> Data {
    _ = try librarySettings()
    let current = files[settingsFile] ?? Presets.defaultBytes
    guard var raw = try JSONSerialization.jsonObject(with: current) as? [String: Any] else {
      throw StudioError("Unreadable project settings.")
    }
    let encoder = JSONEncoder()
    if let preset,
      let values = try JSONSerialization.jsonObject(with: encoder.encode(preset)) as? [String: Any]
    {
      raw.merge(values) { _, v in v }
    }
    if let org {
      try org.validate()
      var existing = raw["library"] as? [String: Any] ?? [:]
      if let values = try JSONSerialization.jsonObject(with: encoder.encode(org)) as? [String: Any]
      {
        existing.merge(values) { _, v in v }
      }
      raw["library"] = existing
    }
    return try JSONSerialization.data(withJSONObject: raw, options: [.sortedKeys])
  }
  func organize(_ title: String, _ update: (inout LibrarySettings) throws -> Void) throws {
    var org = try librarySettings()
    try update(&org)
    try apply(change(title, [settingsFile: try settingsData(nil, org)]))
  }
  func fileEntries(_ ids: Set<String>, group: String, parent: String?) throws {
    try organize("Move in " + group) { org in
      try ensureStudio(
        parent == nil || parent == ""
          || org.folders.contains { $0.id == parent && $0.section == group })
      for id in ids {
        guard let e = index.entries[id], e.group == group, e.movable else {
          throw StudioError("Move items within one section.")
        }
        if e.folder, let i = org.folders.firstIndex(where: { $0.id == e.key }) {
          org.folders[i].parent = parent ?? ""
        } else {
          org.membership[id] = parent
        }
      }
    }
    if let id = ids.sorted().first { reveal(id) }
  }
  func libraryChange(
    _ title: String, _ action: String, _ args: [String: Any], details: String = "",
    file: (String, String)? = nil, copying: String? = nil
  ) throws -> ChangeSet {
    guard let data = files[worldFile], linked else {
      throw StudioError("Create an Objects game first.")
    }
    let locks = !["import", "rename"].contains(action) || args["assign"] != nil
    try ensureStudio(
      !locks || !settings.actorsLocked,
      "Unlock actors before editing placements or their shared defaults.")
    if ["place", "start"].contains(action), let id = args["roomID"] as? Int,
      world?.rooms.first(where: { $0.id == id })?.scripted == true
    {
      throw StudioError(Self.scriptedPlacement)
    }
    if action == "room", let id = args["copy"] as? Int,
      world?.rooms.first(where: { $0.id == id })?.scripted == true
    {
      throw StudioError("The custom runtime controls this room. Create a standard room instead.")
    }
    var input = args
    input["action"] = action
    var edits = [worldFile: try Author.run(data, "library", input).0]
    if let (id, parent) = file {
      var org = try librarySettings()
      var needsSettings = false
      if !parent.isEmpty {
        try ensureStudio(
          org.folders.contains { $0.id == parent && (action != "room" || $0.section == "Rooms") },
          "Choose an existing folder.")
        org.membership[id] = parent
        needsSettings = true
      }
      if action == "room", let next = world?.nextID {
        let size =
          (args["copy"] as? Int).flatMap { index.sizes[$0] }
          ?? RoomSize(width: args["width"] as? Int ?? 20, height: args["height"] as? Int ?? 18)
        if size.scrolls {
          switch scrollingSupport {
          case .upgrade:
            edits.merge(try ScrollingSupport.replacement(audio: files[audioFile] != nil)) {
              _, new in new
            }
          case .custom: throw StudioError(ScrollingSupport.unavailable)
          case .ready: break
          }
        }
        if size.padded {
          if org.roomSizes == nil { org.roomSizes = [:] }
          org.roomSizes?[String(next)] = size
          needsSettings = true
        }
      }
      if needsSettings { edits[settingsFile] = try settingsData(nil, org) }
    }
    try carryAudio(action, args, &edits, copying: copying)
    var result = try change(title, edits, details: details)
    result.scope = ProposalScope(selection: nav.selected, locked: locks)
    return result
  }
  func performLibrary(
    _ title: String, _ action: String, _ args: [String: Any], file: (String, String)? = nil,
    select: String? = nil
  ) {
    handle {
      try apply(libraryChange(title, action, args, file: file))
      if let select { reveal(select) }
    }
  }
  func syncSelection() {
    guard let w = world else { return }
    if let use = selectedUse {
      room = use.room
      slot = use.slot
      cell = use.actor.y * w.rooms[room].columns + use.actor.x
    } else {
      if let i = w.rooms.firstIndex(where: { $0.id == nav.roomID }) { room = i }
      if !w.rooms.indices.contains(room) { room = 0 }
      slot = -1
      if selection == nil && !["workspace:budget", "workspace:dialogue"].contains(nav.selected) {
        if section == .art {
          section = .room
          nav.mode = .room
          selectedPixels = []
        }
        nav.selected = "room:\(w.rooms[room].id ?? room)"
      }
    }
    nav.roomID = w.rooms[room].id
    if nav.tool == .place && placementBlock != nil { setRoomTool(.select) }
    if !roomSize(w.rooms[room]).contains(cell) { cell = 0 }
    nav.peers = nav.peers.filter { index.entries[$0] != nil }
    if let id = nav.placement, index.entries["object:" + id] == nil {
      nav.placement = nil
      nav.tool = .select
    }
  }
  func choose(_ id: String, open: Bool = false, remember: Bool = true) {
    let workspace = id == "workspace:budget" || id == "workspace:dialogue"
    guard workspace || index.entries[id] != nil else { return }
    if remember && (nav.selected != id || (id.hasPrefix("room:") && open && nav.mode != .room)) {
      nav.history.append((nav.selected, nav.roomID, zoom, nav.mode, tile))
    }
    if nav.selected != id { selectedPixels = [] }
    if workspace {
      nav.selected = id
      nav.peers = []
      nav.mode = id == "workspace:dialogue" ? .dialogue : .room
      section = id == "workspace:budget" ? .budget : .room
      slot = -1
      setRoomTool(.select)
      return
    }
    guard let e = index.entries[id] else { return }
    if !["room", "instance"].contains(e.kind) && nav.tool == .place { setRoomTool(.select) }
    if e.folder && picture != nil {
      section = .room
      nav.mode = .room
    }
    nav.selected = id
    nav.peers = [id]
    nav.focusField = nil
    if e.folder {
      nav.remember(root)
      return
    }
    nav.mode = nav.mode == .world && !open ? .world : .room
    section = .room
    switch e.kind {
    case "room": nav.roomID = Int(e.key)
    case "object": if open { nav.mode = .editor }
    case "picture":
      section = .art
      tile = 0
    case "sheet", "sprite", "pose", "frame":
      section = .art
      tile = e.artIndex ?? 0
    case "file":
      source = e.key
      selectedLink = nil
      section = .code
    case "handler":
      if let link = index.handlers[id] {
        source = link.file
        selectedLink = link
        section = .code
      }
    default: break
    }
    syncSelection()
    nav.remember(root)
  }
  func showMap(_ mode: LibraryNavigation.Mode) {
    guard let r = level else { return }
    choose("room:\(r.id ?? room)", open: true)
    nav.mode = mode
  }
  func selectArt(_ n: Int) {
    guard linked else {
      tile = n
      return
    }
    if let e = index.entries.values.first(where: {
      ($0.kind == "sprite" || $0.kind == "pose") && $0.artIndex == n
    }) {
      reveal(e.id)
    } else if poses.isEmpty, let s = world?.sprites?.first(where: { $0.tiles.contains(n) }) {
      reveal("sprite:" + s.id)
      tile = n
    } else if index.entries["frame:\(n)"] != nil {
      reveal("frame:\(n)")
    } else {
      tile = n
    }
  }
  func reveal(_ id: String) {
    guard let e = index.entries[id] else {
      status = "No matching entry. Check its source and rebuild."
      return
    }
    nav.search = ""
    nav.closed.remove(e.group)
    var parent = e.parent
    while let ancestor = index.entries[parent] {
      nav.expanded.insert(parent)
      parent = ancestor.parent
    }
    if nav.selected != id { choose(id) }
    nav.reveal = id
    nav.scroll[e.group] = id
    nav.remember(root)
  }
  func back() {
    while let last = nav.history.last,
      index.entries[last.0] == nil && !last.0.hasPrefix("workspace:")
    {
      nav.history.removeLast()
    }
    guard let (id, r, z, mode, frame) = nav.history.popLast() else { return }
    nav.roomID = r
    zoom = z
    choose(id, remember: false)
    if section == .art && picture == nil {
      tile = frame
      reveal(id)
    }
    nav.mode = mode
  }
}
