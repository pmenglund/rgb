// SPDX-License-Identifier: MIT
import Foundation

enum GameStarter: String, CaseIterable {
  case blank, relay
  case relayRules = "relay-rules"
  case guards, layers, platformer
  case topDown = "top-down"
  case dungeon, camera, objects

  var title: String { self == .objects ? "Objects" : rawValue }

  var summary: String {
    switch self {
    case .blank: "One empty room with directional movement. Add your own rules."
    case .objects:
      "Place reusable players, sentries and items in rooms. Edit shared defaults or individual instances."
    case .relay: "A multi-room quest with switches, dialogue, sentries and saves."
    case .relayRules: "The relay quest with editable Rust rules for doors and conversations."
    case .guards: "Link guards to a chest and trigger an event when the last guard falls."
    case .layers: "Paint two rooms, edit collision separately and animate a walk cycle."
    case .platformer: "Run and jump with gravity in a single room."
    case .topDown: "A single-room puzzle with a pressure plate and a gate."
    case .camera: "Explore a scrolling world. Use rgb edit to paint its four sections."
    case .dungeon:
      "Explore connected rooms with enemies, items and saves. Use rgb edit for maps and sprites."
    }
  }
}

enum GameTarget: String, CaseIterable {
  case dmg, hybrid, cgb
  var label: String {
    switch self {
    case .dmg: "Game Boy (dmg)"
    case .hybrid: "Game Boy and Color (hybrid)"
    case .cgb: "Game Boy Color only (cgb)"
    }
  }
  var flag: String {
    switch self {
    case .dmg: "None"
    case .hybrid: "Hybrid"
    case .cgb: "CgbOnly"
    }
  }

  // Keep the generated manifest and header in sync. A build that has to
  // repair its own inputs cannot pass Studio's unchanged-source check.
  func configure(_ root: URL) throws {
    for (path, key, initial, value) in [
      ("rgb.toml", "target", "dmg", rawValue), ("header.toml", "cgb_flag", "None", flag),
    ] {
      let file = try SourceFile.read(path, in: root)
      let old = "\(key) = \"\(initial)\""
      guard let text = String(data: file.bytes, encoding: .utf8),
        text.components(separatedBy: "\n").filter({ $0 == old }).count == 1
      else { throw StudioError("Unexpected \(key) in \(path). Check the selected RGB tools.") }
      if initial != value {
        let updated = text.components(separatedBy: "\n").map {
          $0 == old ? "\(key) = \"\(value)\"" : $0
        }.joined(separator: "\n")
        try Data(updated.utf8).write(to: root.appendingPathComponent(path), options: .atomic)
      }
    }
  }
}

struct GameSettings: Equatable {
  var name: String
  var template: GameStarter
  var target: GameTarget

  func validate() throws {
    // Match tools/rom/src/identity.rs. The name is a single directory component.
    let reserved = ["rgb_game", "rgb_hal", "rgb_target", "gb_rt", "gb_bank"]
    try ensureStudio(
      name.utf8.count <= 64 && name.wholeMatch(of: #/[a-z][a-z0-9_-]*/#) != nil
        && !reserved.contains(name.replacingOccurrences(of: "-", with: "_")),
      "Use a game name of 1–64 lowercase letters, digits, - or _, starting with a letter. Avoid RGB dependency names."
    )
  }

  // A deliberately small YAML front matter format. Never scan the prose
  // for settings, follow paths from it, or interpolate it into a command.
  static func read(_ markdown: String) throws -> Self? {
    let normalized = markdown.replacingOccurrences(of: "\r\n", with: "\n")
    let lines = normalized.split(separator: "\n", maxSplits: 6, omittingEmptySubsequences: false)
    guard lines.first == "---" || lines.first == "\u{feff}---" else { return nil }
    // Other tools also use front matter. Only an RGB block requests
    // automatic settings. Never treat a broken RGB block as defaults.
    if lines.count < 2 || lines[1] != "rgb:" {
      let front = normalized.split(separator: "\n", maxSplits: 128).dropFirst().prefix {
        $0.trimmingCharacters(in: .whitespacesAndNewlines) != "---"
      }
      guard front.contains(where: { $0.trimmingCharacters(in: .whitespaces).hasPrefix("rgb:") })
      else { return nil }
    }
    let invalid = StudioError(
      "Check the SPEC.md header. Between --- lines, put rgb: followed by name, template and target on separate lines indented two spaces. Use each setting once."
    )
    guard lines.count == 7, lines[1] == "rgb:", lines[5] == "---" else { throw invalid }
    var fields = [String: String]()
    for line in lines[2...4] {
      let parts = line.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
      guard parts.count == 2, line.hasPrefix("  "), parts[1].hasPrefix(" ") else { throw invalid }
      let key = String(parts[0].dropFirst(2))
      let value = parts[1].trimmingCharacters(in: .whitespaces)
      guard ["name", "template", "target"].contains(key), fields[key] == nil, !value.isEmpty
      else { throw invalid }
      fields[key] = value
    }
    guard let name = fields["name"], let starter = fields["template"],
      let hardware = fields["target"]
    else { throw invalid }
    guard let template = GameStarter(rawValue: starter) else {
      throw StudioError(
        "Unknown RGB template. Choose one of \(GameStarter.allCases.map(\.rawValue).joined(separator: ", "))."
      )
    }
    guard let target = GameTarget(rawValue: hardware) else {
      throw StudioError("Unknown RGB target. Use dmg, hybrid or cgb.")
    }
    try ensureStudio(
      !lines[6].trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
      "Add the game design after the SPEC.md header.")
    let settings = Self(name: name, template: template, target: target)
    try settings.validate()
    return settings
  }

  func destination(in parent: URL) throws -> URL {
    try validate()
    let url = parent.appendingPathComponent(name, isDirectory: true)
    var info = stat()
    try ensureStudio(
      lstat(url.path, &info) != 0 && errno == ENOENT,
      "Choose a different name or location. The game folder already exists.")
    return url
  }
}

struct GameDesign {
  let folder: URL
  let spec: SourceFile
  let intent: SourceFile?
  let recommendation: GameSettings?

  init(url: URL) throws {
    try ensureStudio(
      url.isFileURL && url.lastPathComponent == "SPEC.md", "Choose a file named SPEC.md.")
    folder = url.deletingLastPathComponent()
    spec = try SourceFile.read("SPEC.md", in: folder)
    guard let text = String(data: spec.bytes, encoding: .utf8),
      !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, !text.contains("\0")
    else { throw StudioError("Choose a nonempty UTF-8 SPEC.md file.") }
    recommendation = try GameSettings.read(text)
    intent = try? SourceFile.read("INTENT.md", in: folder)
  }

  func create(
    in parent: URL, settings: GameSettings, includeIntent: Bool,
    command: CommandHandle = CommandHandle(), generate: ([String]) throws -> Void
  ) throws -> URL {
    let destination = try settings.destination(in: parent)
    let staging = parent.appendingPathComponent(".rgb-design-" + UUID().uuidString)
    try ensureStudio(mkdir(staging.path, 0o700) == 0, "Cannot create a game in this location.")
    defer { try? FileManager.default.removeItem(at: staging) }
    let game = staging.appendingPathComponent(settings.name)
    try generate([
      "new", "--template", settings.template.rawValue, "--name", settings.name, game.path,
    ])
    try ensureStudio(
      try SourceFile.read(".rgb-project", in: game).bytes == Data("rgb-starter-v2\n".utf8),
      "Use the current RGB tools to create a standalone game.")
    _ = try SourceFile.read("src/game.rs", in: game)
    try settings.target.configure(game)
    var documents = ["SPEC.md": spec]
    if includeIntent {
      guard let intent else {
        throw StudioError("INTENT.md is unavailable. Select the design again.")
      }
      documents["INTENT.md"] = intent
    }
    for (name, source) in documents {
      try ensureStudio(
        try SourceFile.read(name, in: folder) == source,
        "\(name) changed. Select the design again to review the current version.")
      try PrivateFiles.write(source.bytes, at: game.appendingPathComponent(name))
    }
    try ensureStudio(!command.cancelled, "Cancelled before creating the game.")
    guard renamex_np(game.path, destination.path, UInt32(RENAME_EXCL)) == 0 else {
      throw StudioError(
        "Could not move the completed game into this folder. Choose a new name or location.")
    }
    return destination
  }
}
