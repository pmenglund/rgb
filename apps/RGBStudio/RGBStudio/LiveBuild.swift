// SPDX-License-Identifier: MIT
import Foundation

extension BuildInputs {
  func liveIndex() throws -> Data {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    return try encoder.encode(files.mapValues(\.fingerprint))
  }

  // Emit the same descriptor-bound map as the door examples. Unknown or
  // older fields make a target unavailable. No fallback from a screenshot.
  func publish(_ run: URL, id: UUID) throws -> String {
    let fm = FileManager.default
    let output = run.appendingPathComponent("target/inspection")
    let names = try fm.contentsOfDirectory(atPath: output.path).filter {
      $0.hasSuffix(".gb") || $0.hasSuffix(".gbc")
    }
    guard names.count == 1, let name = names.first else {
      throw StudioError("Missing inspection cartridge.")
    }
    let rom = try SourceFile.read(name, in: output, limit: 524288).bytes.fingerprint
    let descriptor = try SourceFile.read(
      (name as NSString).deletingPathExtension + ".inspect.json", in: output
    ).bytes
    let doc = try JSONSerialization.jsonObject(with: descriptor) as? [String: Any]
    try ensureStudio(doc?["rom_sha256"] as? String == rom, "Inspection descriptor mismatch.")
    let folder = try PrivateFiles.folder("Live/" + id.uuidString)
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    let source = "src/game.rs"
    let step = SourceLink(file: source, symbol: "Room::step", anchor: "fn step(")
    let drone = SourceLink(file: source, symbol: "Room::drone", anchor: "fn drone(")
    let draw = SourceLink(file: source, symbol: "Room::draw", anchor: "fn draw(")
    var targets = [PickTarget]()
    func actor(
      _ key: String, _ label: String, _ x: String, _ y: String, _ links: [SourceLink],
      _ room: String = "Start",
      code: Int? = nil, field: String? = nil, placement: Int? = nil, tracked: Bool = false,
      instanceID: String? = nil, objectID: String? = nil
    ) {
      targets.append(
        PickTarget(
          id: key, name: label, room: room, layer: "Actors", order: 10 - (placement ?? 0),
          x: 0, y: 0, w: 8, h: 8, column: "game." + x, row: "game." + y,
          lifetime: tracked ? "game.room_lifetime" : nil,
          scale: 8,
          fields: ["game." + x, "game." + y]
            + (tracked ? ["game.clock", "game.room_lifetime"] : []),
          links: links, roomField: field, roomCode: code, placement: placement,
          instanceID: instanceID, objectID: objectID))
    }
    if let data = files[worldFile] {
      let world = try World.read(data)
      let hasRules = files[rulesFile] != nil && files[interactionFile] != nil
      for (index, level) in world.rooms.enumerated() {
        let code = level.id ?? index
        let room = level.name ?? "Room"
        if files[guardFile] != nil {
          targets.append(
            PickTarget(
              id: "chest", name: "Chest", room: room, layer: "Objects", order: 1, x: 80, y: 80,
              w: 8, h: 8,
              column: nil, row: nil, lifetime: nil, scale: nil,
              fields: ["game.open", "game.sounds", "game.defeated"],
              links: [step, SourceLink(file: source, symbol: "Room::defeat", anchor: "fn defeat(")])
          )
          break
        }
        let firstTarget = targets.count
        let layers = files[collisionFile] != nil
        let condition = layers ? "game.room" : "game.room_id"
        actor(
          "player.\(code)", "Player", layers ? "x" : "column", layers ? "y" : "row", [step], room,
          code: code, field: condition, tracked: !layers,
          objectID: world.definitions?.first { $0.kind == "player" }?.id)
        var enemy = 0
        for (slot, obj) in (level.objects ?? []).enumerated() {
          if obj.kind == "enemy" && !layers {
            guard enemy < 2 else { continue }
            let prefix = enemy == 0 ? "sentry_" : "second_"
            actor(
              "enemy.\(code).\(slot)", "Sentry \(enemy+1)", prefix + "x", prefix + "y",
              [draw, drone], room,
              code: code, field: condition, placement: slot, tracked: true, instanceID: obj.id,
              objectID: obj.definition)
            enemy += 1
          } else if hasRules || obj.id != nil, let fields = RuleFields(obj) {
            targets.append(
              PickTarget(
                id: "placement.\(code).\(slot)",
                name: world.definitions?.first { $0.id == obj.definition }?.name
                  ?? RuleFields.name(obj.kind),
                room: room, layer: "Objects", order: 0, x: obj.x * 8, y: obj.y * 8, w: 8, h: 8,
                column: nil, row: nil, lifetime: obj.id == nil ? nil : "game.room_lifetime",
                scale: nil,
                fields: ["game.power", "game.dialogue"],
                links: hasRules ? RuleFunction.links(for: obj.kind) : [draw, step],
                roomField: condition, roomCode: code, placement: slot,
                ruleSummary: fields.summary(obj.kind), instanceID: obj.id, objectID: obj.definition)
            )
          } else if layers {
            targets.append(
              PickTarget(
                id: "placement.\(code).\(slot)", name: obj.kind.capitalized,
                room: room, layer: "Objects", order: 0, x: obj.x * 8, y: obj.y * 8, w: 8, h: 8,
                column: nil, row: nil, lifetime: nil,
                scale: nil, fields: ["game.trigger"], links: [draw, step], roomField: condition,
                roomCode: code, placement: slot))
          }
        }
        if level.mapSize.scrolls && !level.scripted {
          for i in firstTarget..<targets.count {
            targets[i].mapColumns = level.columns
            targets[i].mapRows = level.rows.count
          }
        }
      }
    } else if files[roomFile] != nil {
      actor("player", "Player", "player_x", "player_y", [step])
    }
    let index = try liveIndex()
    let map = BuildMap.Manifest(
      version: 1, revision: index.fingerprint, descriptor: descriptor.fingerprint, rom: rom,
      targets: targets)
    let bytes = try encoder.encode(map)
    let receipt = BuildMap.Receipt(
      version: 1, manifest: bytes.fingerprint, revision: index.fingerprint,
      descriptor: descriptor.fingerprint, rom: rom)
    let snapshot = folder.appendingPathComponent("snapshot/src")
    try fm.createDirectory(at: snapshot, withIntermediateDirectories: true)
    guard let game = files[source] else { throw StudioError("Missing game logic.") }
    try PrivateFiles.write(game, at: snapshot.appendingPathComponent("game.rs"))
    if let rules = files[rulesFile], files[interactionFile] != nil {
      try PrivateFiles.write(rules, at: snapshot.appendingPathComponent("rules.rs"))
    }
    try PrivateFiles.write(index, at: folder.appendingPathComponent("inputs.json"))
    try PrivateFiles.write(bytes, at: folder.appendingPathComponent("selection.json"))
    try PrivateFiles.write(
      encoder.encode(receipt), at: folder.appendingPathComponent("receipt.json"))
    return index.fingerprint
  }
}
