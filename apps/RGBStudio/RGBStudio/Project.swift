// SPDX-License-Identifier: MIT
import AppKit
import SwiftUI

let posesFile = "assets/poses.json"
let worldFile = "assets/studio.json"
let rulesFile = "src/rules.rs"
let interactionFile = "src/interaction.rs"
let roomFile = "assets/rooms/start.json"
let artFile = "assets/tiles.png"
let metaFile = "assets/metasprite.json"
let playerFile = "assets/player.png"
let settingsFile = ".rgb-studio/settings.json"

enum Section: String, CaseIterable, Identifiable {
  case room = "Rooms"
  case art = "Sprites"
  case code = "Code"
  case budget = "Cartridge"
  var id: String { rawValue }
  var icon: String {
    switch self {
    case .room: return "square.grid.3x3"
    case .art: return "paintbrush"
    case .code: return "chevron.left.forwardslash.chevron.right"
    case .budget: return "memorychip"
    }
  }
}

@MainActor final class Project: ObservableObject {
  let root: URL
  let epoch = UUID()
  let identity: UInt64
  let identityDevice: Int32
  let inspection: Bool
  var original: [String: SourceFile] = [:]
  private(set) var colorSource: Result<GameColors, Error>?
  private(set) var guideFile: Result<GuideFile, Error>?
  private(set) var poses: [TilePose] = []
  private(set) var metasprite: Metasprite?
  @Published var files: [String: Data] = [:] {
    didSet {
      if files[audioFile] != oldValue[audioFile] { audition.stop() }
      if files[metaFile] != oldValue[metaFile] {
        metasprite = files[metaFile].flatMap { try? Metasprite.read($0) }
      }
    }
  }
  @Published var nav = LibraryNavigation()
  let audition = Audition()
  var audioCache: (Data, AudioBook)?
  var reportCache: (Data, Data, AudioReport)?
  var cachedIndex: (UInt64, LibraryIndex)?
  @Published var tile = 2
  @Published var room = 0
  @Published var cell = 0
  @Published var slot = -1
  @Published var terrainVisible = true
  @Published var collisionVisible = false
  @Published var guides = false
  @Published var locked = false
  @Published var selectedPixels = Set<Int>()
  @Published var section: Section = .room
  @Published var source = "src/game.rs"
  @Published var status = "" {
    didSet { if !status.isEmpty { AccessibilityNotification.Announcement(status).post() } }
  }
  @Published var captured: Handoff?
  private(set) var sourceJump: UInt64 = 0
  @Published var selectedLink: SourceLink? {
    didSet { sourceJump &+= 1 }
  }
  @Published var evidence: Evidence?
  @Published var zoom = 1.0
  @Published var ruleResult: (report: RuleReport, inputs: String)?
  @Published var revision: UInt64 = 0 {
    didSet {
      ruleResult = nil
      drafts?.schedule(self)
    }
  }
  @Published var undos = [ChangeSet]()
  @Published var redos = [ChangeSet]()
  @Published var pending: ChangeSet?
  @Published var busy = false
  @Published var runningCommand: CommandHandle?
  var measuredInputs: String?
  @Published var comparison: PreviewResult?
  var buildFolder: URL?
  var launches = [UUID: String]()
  func purgeLaunches() {
    audition.stop()
    for id in launches.keys {
      for folder in ["Runs", "Live"] {
        try? FileManager.default.removeItem(
          at: PrivateFiles.base.appendingPathComponent(folder + "/" + id.uuidString))
      }
    }
    launches.removeAll()
  }
  var drafts: DraftRecovery?
  @Published var draftError: String?
  var trusted = false
  @Published var showLog = false
  @Published var measurement: Data?
  @Published var previousMeasurement: Data?
  @Published var includeBudget = false
  @Published var measuredRevision: UInt64?
  @Published var buildLog = ""
  var saved: [String: Data] {
    var result = original.mapValues(\.bytes)
    if (result[collisionFile] != nil
      || result[worldFile].flatMap({ try? World.read($0) })?.version == 3)
      && result[settingsFile] == nil
    {
      result[settingsFile] = Presets.defaultBytes
    }
    if result[spriteSource] == nil, result[worldFile].flatMap({ try? World.read($0) })?.version == 3
    {
      result[spriteSource] = SpriteBook.empty
    }
    return result
  }
  var dirty: Bool { files != saved }
  var name: String { root.lastPathComponent }
  var rust: [String] {
    files.keys.filter {
      $0.hasSuffix(".rs") && $0 != ScrollingSupport.compiler && $0 != ScrollingSupport.sdk
        && !$0.hasSuffix("/src/audio.rs")
    }.sorted()
  }
  var mapFile: String { files[worldFile] == nil ? roomFile : worldFile }
  func text(_ file: String) -> String { String(decoding: files[file] ?? Data(), as: UTF8.self) }

  init(root: URL) throws {
    self.root = root
    var st = stat()
    try ensureStudio(
      lstat(root.path, &st) == 0 && st.st_mode & S_IFMT == S_IFDIR,
      "Choose an unlinked game folder.")
    identity = st.st_ino
    identityDevice = st.st_dev
    try SaveTransaction(root: root, identity: st.st_ino).recover()
    let marker = try SourceFile.read(".rgb-project", in: root, limit: 64).bytes
    inspection = marker == Data("rgb-inspection-copy-v1\n".utf8)
    try ensureStudio(
      inspection
        || ["rgb-starter-v1\n", "rgb-starter-v2\n"].contains(
          String(decoding: marker, as: UTF8.self)),
      "Choose a game created with RGB.")
    let prefix = inspection ? "examples/pressure-plate-rom/" : ""
    var candidates =
      inspection
      ? []
      : [
        roomFile, worldFile, playerFile, artFile, settingsFile, guardFile, collisionFile, rulesFile,
        interactionFile, audioFile, "src/soundtrack.rs",
      ]
    if !inspection,
      FileManager.default.fileExists(atPath: root.appendingPathComponent("assets/world.json").path),
      !FileManager.default.fileExists(atPath: root.appendingPathComponent(worldFile).path)
    {
      candidates.append(metaFile)
    }
    if !inspection,
      FileManager.default.fileExists(atPath: root.appendingPathComponent(worldFile).path)
    {
      candidates.append(posesFile)
    }
    for file in candidates
      + [
        "game.rs", "lib.rs", "inspect_fields.rs", "art.rs", "inspection.rs", "combat.rs",
        "video.rs",
      ].map({
        prefix + "src/" + $0
      })
    {
      guard FileManager.default.fileExists(atPath: root.appendingPathComponent(file).path) else {
        continue
      }
      original[file] = try SourceFile.read(file, in: root)
    }
    if let data = original[worldFile]?.bytes,
      (try? JSONSerialization.jsonObject(with: data) as? [String: Any])?["version"] as? Int == 3
    {
      let opened = try World.read(data)
      if original["src/soundtrack.rs"] != nil || original[audioFile] != nil {
        guard let book = original[audioFile]?.bytes, original["src/soundtrack.rs"] != nil else {
          throw StudioError("Missing audio source or player. Restore the matching Objects project.")
        }
        // Check capabilities as data. Opening a project never runs its code.
        for key in ["tools/rom/src/audio.rs", "crates/rgb-game/src/audio.rs"] {
          let source = try SourceFile.read(key, in: root)
          try ensureStudio(
            String(decoding: source.bytes, as: UTF8.self)
              .contains("pub const STUDIO_AUDIO_VERSION: u8 = 1;"),
            "Incompatible audio tools in \(key). Restore the matching compiler and SDK.")
          original[key] = source
        }
        reportCache = (data, book, try AudioPipe.check(data, book))
        audioCache = (book, try JSONDecoder().decode(AudioBook.self, from: book))
      }
      for name in [ScrollingSupport.compiler, ScrollingSupport.sdk] {
        if let input = try? SourceFile.read(name, in: root) { original[name] = input }
      }
      if opened.rooms.contains(where: \.scripted) {
        try ensureStudio(
          original[ScrollingSupport.compiler].map {
            String(decoding: $0.bytes, as: UTF8.self).contains("pub fn compile_wide(")
          } == true,
          "80 × 18 rooms require the project’s wide terrain compiler. Restore its custom tools/rom/src/studio.rs."
        )
        try ensureStudio(
          opened.rooms.allSatisfy { $0.scripted || $0.mapSize == RoomSize() },
          "The wide terrain compiler supports 20 × 18 screens and 80 × 18 scripted rooms.")
      }
      if FileManager.default.fileExists(atPath: root.appendingPathComponent(spriteSource).path) {
        let source = try SourceFile.read(spriteSource, in: root)
        _ = try SpriteBook.read(source.bytes)
        original[spriteSource] = source
      }
    }
    files = saved
    if let data = files[posesFile] {
      try ensureStudio(
        world?.version == 2 || linked, "Tile poses require a version 2 or 3 world.")
      poses = try TilePose.read(data)
      tile = 72
    }
    if let data = files[metaFile] {
      metasprite = try Metasprite.read(data)
      tile = 0
    }
    guard let main = rust.first(where: { $0.hasSuffix("game.rs") }) ?? rust.first else {
      throw StudioError("Missing game source.")
    }
    source = hasRules ? rulesFile : main
    if files[mapFile] == nil { section = .code }
    if linked {
      if let source = GameColors.read(root), let w = world {
        do {
          let game = try source.get()
          _ = try ColorPreview(game, w, bytes: game.bankFile.bytes)
          colorSource = source
          original[GameColors.file] = game.bankFile
          files[GameColors.file] = game.bankFile.bytes
        } catch {
          colorSource = .failure(error)
        }
      }
      guideFile = GuideFile.read(root)
      nav.restore(root)
      if index.entries[nav.selected] != nil {
        choose(nav.selected, remember: false)
      } else {
        syncSelection()
      }
      zoom =
        UserDefaults.standard.object(forKey: LibraryNavigation.key(root) + ".zoom") as? Double ?? 1
      if !index.warnings.isEmpty { status = index.warnings.joined(separator: " · ") }
    }
  }
  func handle(_ action: () throws -> Void) {
    do { try action() } catch { status = error.localizedDescription }
  }
  func focus(_ packet: Handoff, map: BuildMap) throws {
    guard packet.revision == map.receipt.revision, packet.liveID == map.liveID,
      packet.capture.state.rom == map.receipt.rom,
      packet.capture.state.descriptor == map.receipt.descriptor,
      let target = map.targets.first(where: { $0.id == packet.selection }),
      target.bounds(packet.capture.state) != nil,
      let link = packet.symbol == nil
        ? target.links.last : target.links.first(where: { $0.symbol == packet.symbol })
    else { throw StudioError("No matching source. Choose the recorded build.") }
    _ = try map.excerpt(link)
    try ensureStudio(
      files[link.file]?.fingerprint == map.inputs[link.file]
        && (try? SourceFile.read(link.file, in: root)) == original[link.file],
      "Captured revision \(packet.revision.prefix(10)) differs from this draft. Rebuild before following the link."
    )
    if let id = packet.liveID {
      try ensureStudio(
        launches[id] == map.receipt.revision && files == saved,
        "This capture belongs to an earlier build. Save or undo edits and play again.")
      try verifyDisk()
      let current = try BuildInputs(root)
      try ensureStudio(
        current.files.mapValues(\.fingerprint) == map.inputs,
        "The game changed. Play with Inspection again to refresh the link.")
      if let code = target.roomCode, let w = world {
        guard let i = w.rooms.indices.first(where: { (w.rooms[$0].id ?? $0) == code }) else {
          throw StudioError("The room is no longer present.")
        }
        if w.version == 3 {
          if let n = target.placement {
            guard let actors = w.rooms[i].objects, actors.indices.contains(n),
              let instance = target.instanceID, let object = target.objectID,
              actors[n].id == instance, actors[n].definition == object,
              target.lifetime == "game.room_lifetime",
              packet.capture.state.field("game.room_lifetime") != nil
            else {
              throw StudioError("No matching linked instance in this build.")
            }
            reveal("instance:" + instance)
          } else {
            guard let player = target.objectID,
              w.definitions?.first(where: { $0.kind == "player" })?.id == player
            else { throw StudioError("No matching player.") }
            nav.roomID = code
            reveal("object:" + player)
          }
          nav.mode = .room
        }
        room = i
        slot = target.placement ?? -1
      }
    }
    source = link.file
    selectedLink = link
    captured = packet
    section = linked && packet.symbol == nil ? .room : .code
    status = target.summary(packet.capture.state)
  }
  func edit(_ bytes: Data, file: String) {
    guard files[file] != bytes else { return }
    handle { try apply(change("Edit " + file, [file: bytes]), reviewed: false) }
  }
}
