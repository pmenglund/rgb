import AppKit
import SwiftUI
import XCTest

@testable import RGBStudio

final class StudioTests: XCTestCase {
  @MainActor func testTilePoses() throws {
    let fm = FileManager.default
    let root = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try fm.createDirectory(
      at: root.appendingPathComponent("assets"), withIntermediateDirectories: true)
    defer { try? fm.removeItem(at: root) }
    try fm.createDirectory(
      at: root.appendingPathComponent("src"), withIntermediateDirectories: true)
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    try Data("fn main() {}".utf8).write(to: root.appendingPathComponent("src/game.rs"))
    let template = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("examples/pressure-plate-rom/templates/relay/assets/studio.json")
    try fm.copyItem(at: template, to: root.appendingPathComponent(worldFile))
    let file = root.appendingPathComponent(posesFile)
    try Data(#"[{"name":"Walk","tiles":[32,33,34,34]}]"#.utf8).write(to: file)
    XCTAssertThrowsError(try Project(root: root))
    try Data(#"[{"name":"Walk","tiles":[32,33,34,35]}]"#.utf8).write(to: file)
    let p = try Project(root: root)
    XCTAssertEqual(p.artWidth, 16)
    XCTAssertEqual(p.artHeight, 16)
    let original = try p.pixels(p.tile)
    XCTAssertEqual(original.count, 256)
    let points = [119, 120, 135, 136].map { [$0, (original[$0] + 1) % 4] }
    XCTAssertThrowsError(try p.artChange(tile: 72, points: [[256, 1]]))
    try p.apply(p.artChange(tile: 72, points: points))
    for (i, offset) in [63, 56, 7, 0].enumerated() {
      XCTAssertEqual(try p.pixels(32 + i)[offset], points[i][1])
    }
    let changed = try p.pixels(72)
    p.undo()
    XCTAssertEqual(try p.pixels(72), original)
    XCTAssertFalse(p.dirty)
    p.undo(true)
    try p.save()
    let opened = try Project(root: root)
    XCTAssertEqual(try opened.pixels(72), changed)
    opened.tile = 3
    XCTAssertEqual(opened.artWidth, 8)
    XCTAssertEqual(try opened.pixels(3).count, 64)
  }

  @MainActor func testSplitSourcesAndCheckpointFlags() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let base = try objectFixture(root)
    XCTAssertEqual(base.index.org.flagPath, "game.power")
    try base.organize("Use checkpoint flags") { $0.flagField = .flags }
    try base.save()
    for (module, methods) in [
      "game": ["step", "enter", "interact"], "combat": ["tick"], "video": ["draw"],
    ] {
      let text = methods.map { "pub fn " + $0 + "() {\n}\n" }.joined()
      try Data(text.utf8).write(to: root.appendingPathComponent("src/" + module + ".rs"))
    }
    let p = try Project(root: root)
    XCTAssertTrue(p.index.warnings.isEmpty, p.index.warnings.joined())
    for file in ["src/video.rs", "src/combat.rs"] {
      XCTAssertTrue(p.rust.contains(file))
      XCTAssertEqual(p.index.entries["file:" + file]?.group, "Code")
    }
    XCTAssertNotNil(p.index.handlers["handler:src/video.rs:Display::draw"])
    XCTAssertNotNil(p.index.handlers["handler:src/combat.rs:Combat::tick"])
    let encoded = Data(#"{"type":"u8","value":17}"#.utf8)
    let flags = try JSONDecoder().decode(Observation.Field.self, from: encoded)
    let game = Observation.Published(
      available: true, game_update: 1, objects: ["game": ["flags": flags]])
    let state = Observation(
      version: 1, session: "session", run: "a", engine: "fixture", rom: "rom",
      descriptor: nil, frame: 1, first: 1, cycle: 1, buttons: 0, game: game)
    XCTAssertEqual(p.index.org.observedFlags(state), 17)
    XCTAssertNil(LibrarySettings().observedFlags(state))
  }

  @MainActor func testLinkedTilePoses() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    func preview(_ p: Project, _ id: String) throws -> SpriteImage {
      let entry = try XCTUnwrap(p.index.entries[id])
      return try XCTUnwrap(LibraryNavigator(p: p).thumbnail(entry))
    }
    let plain = try objectFixture(root)
    // Four animation frames alone do not imply a 2 × 2 pose.
    XCTAssertEqual(plain.index.entries["sprite:walk"]?.hint, "4 fr")
    XCTAssertEqual(try preview(plain, "sprite:walk").columns, 8)
    XCTAssertEqual(try preview(plain, "object:player").colors, try plain.pixels(32))
    let file = root.appendingPathComponent(posesFile)
    try Data(#"[{"name":"Run","tiles":[32,33,44,45]}]"#.utf8).write(to: file)
    let partial = try Project(root: root)
    XCTAssertEqual(try preview(partial, "sprite:walk").colors, try partial.pixels(32))
    let poses = #"[{"name":"Stand","tiles":[32,33,34,35]},{"name":"Run","tiles":[32,33,44,45]}]"#
    try Data(poses.utf8).write(to: file)
    let p = try Project(root: root)
    XCTAssertTrue(p.linked)
    p.choose("sprite:walk")
    XCTAssertEqual(p.tile, 72)
    let original = try p.pixels(p.tile)
    XCTAssertEqual(original.count, 256)
    XCTAssertEqual(p.selection?.hint, "16 × 16")
    let rows = ["sprite:walk", "object:player"]
    for id in rows {
      let image = try preview(p, id)
      XCTAssertEqual(image.columns, 16)
      XCTAssertEqual(image.colors, original)
    }
    let points = [119, 120, 135, 136].map { [$0, (original[$0] + 1) % 4] }
    let edit = try p.artChange(tile: 72, points: points)
    XCTAssertTrue(edit.description.contains("Run"))
    p.tile = 73
    XCTAssertThrowsError(try p.apply(edit))
    p.tile = 72
    try p.apply(edit)
    for point in points {
      XCTAssertEqual(try p.pixels(72)[point[0]], point[1])
    }
    XCTAssertEqual(try p.pixels(73)[119], points[0][1])
    let changed = try p.pixels(72)
    for id in rows { XCTAssertEqual(try preview(p, id).colors, changed) }
    let image = try XCTUnwrap(NSBitmapImageRep(data: p.exportFrame()))
    XCTAssertEqual(image.pixelsWide, 16)
    XCTAssertEqual(image.pixelsHigh, 16)
    p.undo()
    XCTAssertEqual(try p.pixels(72), original)
    for id in rows { XCTAssertEqual(try preview(p, id).colors, original) }
    XCTAssertFalse(p.dirty)
    p.undo(true)
    try p.save()
    let reopened = try Project(root: root)
    XCTAssertEqual(reopened.world?.version, 3)
    XCTAssertEqual(try reopened.pixels(72), changed)
    XCTAssertEqual(reopened.world?.definitions?.count, p.world?.definitions?.count)
    reopened.choose("sprite:cell")
    XCTAssertEqual(reopened.tile, 12)
    XCTAssertEqual(reopened.artWidth, 8)
    XCTAssertEqual(try preview(reopened, "sprite:cell").colors, try reopened.pixels(12))
    try reopened.newPicture("Banner", 24, 16, "")
    let picture = try preview(reopened, reopened.nav.selected)
    XCTAssertEqual(picture.columns, 24)
    XCTAssertEqual(picture.colors.count, 384)
    for id in rows { XCTAssertEqual(try preview(reopened, id).colors, changed) }
  }

  @MainActor func testPlayerRoomSprite() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer {
      try? FileManager.default.removeItem(at: root)
      UserDefaults.standard.removeObject(forKey: LibraryNavigation.key(root))
    }
    let plain = try objectFixture(root)
    let player = try XCTUnwrap(plain.world?.definitions?.first { $0.kind == "player" })
    let single = try XCTUnwrap(RoomSprite(plain, player))
    XCTAssertEqual(single.image.colors, try plain.pixels(32))
    XCTAssertEqual(single.frame(9, 10, 8), CGRect(x: 72, y: 80, width: 8, height: 8))

    let file = root.appendingPathComponent(worldFile)
    var doc = try XCTUnwrap(
      JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
    var art = try XCTUnwrap(doc["art"] as? [String])
    for i in 0...3 { art[32 + i] = String(repeating: String(i), count: 64) }
    doc["art"] = art
    try JSONSerialization.data(withJSONObject: doc).write(to: file)
    let poses = #"[{"name":"Run","tiles":[32,33,44,45]},{"name":"Stand","tiles":[32,33,34,35]}]"#
    try Data(poses.utf8).write(to: root.appendingPathComponent(posesFile))
    let p = try Project(root: root)
    p.choose("room:0")
    let preview = try XCTUnwrap(RoomSprite(p, player))
    XCTAssertTrue(preview.image.transparent)
    XCTAssertEqual(preview.image.columns, 16)
    XCTAssertEqual(preview.image.colors, try p.pixels(73))
    XCTAssertEqual([0, 15, 240, 255].map { preview.image.colors[$0] }, [0, 1, 2, 3])
    XCTAssertEqual(preview.frame(9, 10, 8), CGRect(x: 68, y: 73, width: 16, height: 16))
    XCTAssertEqual(preview.frame(9, 10, 20), CGRect(x: 170, y: 182.5, width: 40, height: 40))
    XCTAssertFalse(preview.hit(CGPoint(x: 69, y: 74), spawn: [9, 10], unit: 8))
    XCTAssertTrue(preview.hit(CGPoint(x: 82, y: 74), spawn: [9, 10], unit: 8))
    XCTAssertFalse(preview.hit(CGPoint(x: 84, y: 74), spawn: [9, 10], unit: 8))
    p.startPlacement(player.id)
    p.activateCell(186)
    try p.apply(XCTUnwrap(p.pending))
    XCTAssertEqual(p.level?.spawn, [6, 9])
    XCTAssertEqual(p.cellDescription(186), "Player start")
    XCTAssertEqual(p.cellDescription(185), "Floor")
    p.undo()
    XCTAssertEqual(p.level?.spawn, [2, 9])
  }

  @MainActor func testOpenIsDataOnly() throws {
    let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(
      at: root.appendingPathComponent("src"), withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: root) }
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    try Data("fn main() {}".utf8).write(to: root.appendingPathComponent("src/game.rs"))
    let before = try FileManager.default.contentsOfDirectory(atPath: root.path).sorted()
    let p = try Project(root: root)
    XCTAssertFalse(p.dirty)
    XCTAssertEqual(p.text(p.source), "fn main() {}")
    XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: root.path).sorted(), before)
  }

  @MainActor func testSaveUndoAndFailure() throws {
    let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(
      at: root.appendingPathComponent("src"), withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: root) }
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    for name in ["game", "lib"] {
      try Data("old".utf8).write(to: root.appendingPathComponent("src/\(name).rs"))
    }
    let p = try Project(root: root)
    let patch = try p.change(
      "Together", ["src/game.rs": Data("a".utf8), "src/lib.rs": Data("b".utf8)])
    try p.apply(patch)
    let save = try SaveTransaction(root: root, identity: p.identity)
    XCTAssertThrowsError(
      try save.save(
        original: p.original, files: p.files,
        beforeWrite: { if $0 == 1 { throw StudioError("injected") } }))
    try p.verifyDisk()
    XCTAssertEqual(p.files, patch.after)
    try p.save()
    p.undo()
    XCTAssertEqual(p.files, patch.before)
    p.undo(true)
    XCTAssertEqual(p.files, patch.after)
    XCTAssertThrowsError(try p.apply(patch))
    p.edit(Data("draft".utf8), file: "src/lib.rs")
    try Data("external".utf8).write(to: root.appendingPathComponent("src/lib.rs"))
    XCTAssertThrowsError(try p.save())
    XCTAssertEqual(p.text("src/lib.rs"), "draft")
    XCTAssertEqual(
      try Data(contentsOf: root.appendingPathComponent("src/lib.rs")), Data("external".utf8))
  }
  @MainActor func testScopedMotionAndBadge() throws {
    let fm = FileManager.default
    let base = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let template = base.appendingPathComponent("examples/pressure-plate-rom/templates")
    let root = fm.temporaryDirectory.resolvingSymlinksInPath().appendingPathComponent(
      UUID().uuidString)
    try fm.createDirectory(
      at: root.appendingPathComponent("src"), withIntermediateDirectories: true)
    try fm.createDirectory(
      at: root.appendingPathComponent("assets"), withIntermediateDirectories: true)
    defer { try? fm.removeItem(at: root) }
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    try Data("fn test() {}".utf8).write(to: root.appendingPathComponent("src/game.rs"))
    try fm.copyItem(
      at: template.appendingPathComponent("relay/assets/studio.json"),
      to: root.appendingPathComponent(worldFile))
    let p = try Project(root: root)
    p.room = 1
    p.slot = 4
    XCTAssertEqual(p.actor?.x, 7)
    let original = p.files
    p.askMove()
    let shared = try XCTUnwrap(p.evidence?.expand?())
    XCTAssertEqual(shared.attachments["Shared usages"]?.components(separatedBy: "\n").count, 14)
    let shade = try p.pixels(36)[0]
    try shared.receive?("[[0,\((shade+1)%4)]]")
    XCTAssertEqual(p.pending?.art, 36)
    p.pending = nil
    XCTAssertEqual(p.files, original)
    let reply = try XCTUnwrap(p.evidence?.receive)
    p.room = 2
    XCTAssertThrowsError(try reply("14"))
    XCTAssertThrowsError(try reply("8\n9"))
    try reply("8")
    try p.apply(try XCTUnwrap(p.pending))
    XCTAssertEqual(p.world?.rooms[1].objects?[4].x, 8)
    XCTAssertThrowsError(try reply("8"))
    XCTAssertEqual(p.world?.sentries.count, 14)
    try p.save()
    p.undo()
    XCTAssertEqual(p.files, original)
    try p.save()
    try fm.removeItem(at: root.appendingPathComponent(worldFile))
    try fm.copyItem(
      at: template.appendingPathComponent("player.png"), to: root.appendingPathComponent(playerFile)
    )
    let q = try Project(root: root)
    q.selectedPixels = [27, 28, 35, 36]
    q.askArt()
    let patch = try XCTUnwrap(q.evidence?.receive)
    XCTAssertThrowsError(try patch("[[27,0],[55,1]]"))
    XCTAssertNil(q.pending)
    let prior = try q.pixels(2)
    try patch("[[27,\((prior[27]+1)%4)]]")
    try q.apply(try XCTUnwrap(q.pending))
    let after = try q.pixels(2)
    XCTAssertEqual(after.indices.filter { prior[$0] != after[$0] }, [27])
  }
  func testInheritanceAndLinks() throws {
    var rules = try GuardRules(Data("200001111\n".utf8))
    rules.values[1] = 3
    rules.values[0] = 4
    rules = try GuardRules(rules.data)
    XCTAssertEqual(rules.speeds, [3, 4, 4, 4])
    rules.values[1] = 0
    XCTAssertEqual(try GuardRules(rules.data).speeds, [4, 4, 4, 4])
    XCTAssertThrowsError(try rules.linked([0, 1, 5]))
    XCTAssertEqual(try rules.linked([0, 1, 2]).data, Data("400001110\n".utf8))
  }
  @MainActor func testGuardScopeAndRecovery() throws {
    let fm = FileManager.default
    let template = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("examples/pressure-plate-rom/templates/guards")
    let root = try PrivateFiles.folder("StudioTests").appendingPathComponent(UUID().uuidString)
    try fm.copyItem(at: template, to: root)
    defer { try? fm.removeItem(at: root) }
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    let p = try Project(root: root)
    let path = GuardDependencies.path
    let source = p.text(path)
    let normal = try p.guardChange([0, 1, 2], allowRepair: false)
    XCTAssertEqual(normal.paths, [guardFile])
    for (start, end) in [
      ("    fn defeat(", "    pub fn step("),
      ("            screen.play(Effect {", "        }\n    }\n    pub fn step("),
      (
        "                self.defeat(id, screen);",
        "            }\n        }\n        if screen.input()"
      ),
    ] {
      let lower = try XCTUnwrap(source.range(of: start)?.lowerBound)
      let upper = try XCTUnwrap(source.range(of: end, range: lower..<source.endIndex)?.lowerBound)
      let partial = source.replacingCharacters(in: lower..<upper, with: "")
      p.edit(Data(partial.utf8), file: path)
      XCTAssertThrowsError(try p.guardChange([0, 1, 2], allowRepair: false))
      let expanded = try p.guardChange([0, 1, 2], allowRepair: true)
      XCTAssertEqual(expanded.paths, [guardFile, path])
      XCTAssertEqual(expanded.after[path], Data(source.utf8))
      try p.apply(expanded)
      p.undo()
      XCTAssertEqual(p.text(path), partial)
      p.undo()
      XCTAssertEqual(p.text(path), source)
    }
    p.edit(
      Data(source.replacingOccurrences(of: "period: 1790", with: "period: 1789").utf8), file: path)
    XCTAssertThrowsError(try p.guardChange([0, 1, 2], allowRepair: true))
  }

  @MainActor func testLayerBrushAndTiming() throws {
    let fm = FileManager.default
    let src = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("examples/pressure-plate-rom/templates/layers")
    let root = try PrivateFiles.folder("StudioTests").appendingPathComponent(UUID().uuidString)
    try fm.copyItem(at: src, to: root)
    defer { try? fm.removeItem(at: root) }
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    let p = try Project(root: root)
    let original = p.files
    for room in 0...1 {
      p.room = room
      p.cell = 105
      let stamp = try p.stamp(remove: false)
      XCTAssertEqual(stamp.description, "(5, 4) → 20  (5, 5) → 19  (6, 5) → 24")
      try p.apply(stamp)
      XCTAssertThrowsError(try p.collision())
      p.cell = 106
      let erase = try p.stamp(remove: true)
      XCTAssertEqual(erase.description, "(5, 5) → 17  (6, 5) → 0")
      try p.apply(erase)
      p.undo()
      XCTAssertEqual(p.files, stamp.after)
      try p.apply(p.stamp(remove: true))
    }
    p.updateSettings {
      $0.terrainLocked = true
      $0.actorsLocked = true
    }
    XCTAssertThrowsError(try p.stamp(remove: false))
    XCTAssertThrowsError(
      try p.asset(worldFile, "remove", ["slot": 0], title: "Remove", description: ""))
    try p.apply(
      p.asset(
        worldFile, "timing", ["ticks": 9, "frames": 3], title: "Change timing", description: ""))
    let before = p.files
    p.tile = 33
    let noGuides = try p.exportFrame()
    p.guides = true
    let visibleGuides = try p.exportFrame()
    XCTAssertEqual(noGuides, visibleGuides)
    let exported = try Author.run(visibleGuides, "png", ["width": 8, "frame": 0]).1
    XCTAssertEqual(exported, try p.pixels(33))
    p.terrainVisible = false
    XCTAssertEqual(before, p.files)
    try p.save()
    let q = try Project(root: root)
    XCTAssertEqual(q.files[collisionFile], original[collisionFile])
    XCTAssertEqual(q.files, before)
    q.tile = 33
    XCTAssertEqual(try q.exportFrame(), noGuides)
    XCTAssertEqual(q.world?.ticks, 9)
    XCTAssertEqual(q.world?.frames, 3)
    XCTAssertTrue(q.settings.terrainLocked)
    XCTAssertTrue(q.terrainVisible)
    q.cell = 122
    let group: Set<Int> = [122, 123, 124]
    XCTAssertThrowsError(try q.collision(group))
    XCTAssertThrowsError(try q.askCollision(group))
    q.updateSettings {
      $0.collisionLocked = false
      $0.actorsLocked = false
    }
    let unlocked = q.files
    try q.apply(q.collision())
    q.undo()
    XCTAssertEqual(unlocked, q.files)
    try q.askCollision(group)
    let accept = try XCTUnwrap(q.evidence?.receive)
    XCTAssertThrowsError(try accept("SOLID + all"))
    try accept("SOLID")
    try q.apply(try XCTUnwrap(q.pending))
    q.undo()
    XCTAssertEqual(q.files, unlocked)
    q.undo(true)
    for (i, kind) in ["npc", "switch", "door", "npc", "npc", "npc", "npc"].enumerated() {
      q.cell = 142 + i
      try q.apply(q.placement(kind, to: 1))
    }
    q.cell = 150
    XCTAssertThrowsError(try q.placement("npc", to: 1))
    try q.save()
    let third = try Project(root: root)
    XCTAssertEqual(third.level?.objects?.count, 8)
    XCTAssertEqual(third.level?.objects?[2].kind, "switch")
    XCTAssertEqual(third.level?.objects?[3].target, "Reed")
    XCTAssertEqual(third.files[collisionFile], q.files[collisionFile])
  }
  func testMeasurementScope() throws {
    let sha = String(repeating: "1", count: 64)
    func report(_ mode: String, _ route: String, _ line: Int) throws -> CartridgeReport {
      let data = try JSONSerialization.data(withJSONObject: [
        "studio_version": 1, "mode": mode,
        "route": mode == "preview" ? "idle" : Data(route.utf8).fingerprint, "frames": 30,
        "first_frame": 1, "rom_sha256": sha, "sample": ["line": line],
      ])
      guard let report = CartridgeReport.read(data) else { throw StudioError("invalid") }
      return report
    }
    XCTAssertNil(CartridgeReport.read(Data("{}".utf8)))
    XCTAssertThrowsError(try report("inspection", "A", -1))
    XCTAssertThrowsError(try report("inspection", "A", 41))
    let a = try report("inspection", "A", 11)
    XCTAssertTrue(a.warning)
    XCTAssertTrue(try a.matches(report("inspection", "A", 10)))
    XCTAssertFalse(try a.matches(report("inspection", "B", 11)))
    XCTAssertFalse(try a.matches(report("preview", "A", 11)))
    XCTAssertFalse(try report("inspection", "A", 10).warning)
    XCTAssertTrue(a.context.contains("unknown"))
  }
  @MainActor func testStagingAndCancellation() throws {
    let fm = FileManager.default
    let root = try PrivateFiles.folder("StudioTests").appendingPathComponent(UUID().uuidString)
    let source = root.appendingPathComponent("src")
    try fm.createDirectory(at: source, withIntermediateDirectories: true)
    defer { try? fm.removeItem(at: root) }
    let extra = source.appendingPathComponent("extra.rs")
    try Data("one".utf8).write(to: extra)
    try Data("private".utf8).write(to: root.appendingPathComponent(".env"))
    let input = try BuildInputs(root)
    XCTAssertEqual(Set(input.files.keys), ["src/extra.rs"])
    try Data("two".utf8).write(to: extra)
    XCTAssertNotEqual(input.digest, try BuildInputs(root).digest)
    let staged = root.appendingPathComponent("staged")
    try input.stage(in: staged)
    XCTAssertEqual(
      try Data(contentsOf: staged.appendingPathComponent("src/extra.rs")), Data("one".utf8))
    let start = Date()
    XCTAssertThrowsError(
      try Run.execute(
        URL(fileURLWithPath: "/bin/sh"), ["-c", "trap '' TERM; sleep 9 & echo $! > child; wait"],
        directory: root, timeout: 0.3))
    let child = try XCTUnwrap(
      Int32(
        try String(contentsOf: root.appendingPathComponent("child"), encoding: .utf8)
          .trimmingCharacters(in: .whitespacesAndNewlines)))
    for _ in 0..<20 where kill(child, 0) == 0 { usleep(50000) }
    let result = kill(child, 0)
    let error = errno
    XCTAssertEqual(result, -1)
    XCTAssertEqual(error, ESRCH)
    XCTAssertLessThan(Date().timeIntervalSince(start), 4)
  }
  @MainActor func testCameraStarterOpensInRust() throws {
    XCTAssertTrue(Tools.starters.contains("camera"))
    let fm = FileManager.default
    let template = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("examples/pressure-plate-rom/templates/camera")
    let root = try PrivateFiles.folder("StudioTests").appendingPathComponent(UUID().uuidString)
    try fm.copyItem(at: template, to: root)
    defer { try? fm.removeItem(at: root) }
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    let project = try Project(root: root)
    XCTAssertEqual(project.source, "src/game.rs")
    XCTAssertEqual(project.section, .code)
    XCTAssertFalse(project.dirty)
    XCTAssertEqual(project.tile, 0)
    XCTAssertEqual(project.tilePath, metaFile)
    XCTAssertEqual(project.lastFrame, 3)
    let actor = try XCTUnwrap(project.metasprite)
    XCTAssertEqual(project.artLabel(0), "Pose 1")
    // This fixture also runs through the clean-install compiler and both emulators.
    let fixture = template.deletingLastPathComponent().deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("docs/journal/META01/tall.json")
    var tall = actor
    try tall.resize(8, 16)
    tall.hitbox[1] += 1
    tall.ticks = 9
    tall.frames.removeLast()
    try project.apply(project.characterChange(tall, "Resize and retime"))
    try project.save()
    let configured = try Project(root: root)
    let saved = try XCTUnwrap(configured.files[metaFile])
    XCTAssertEqual(
      try JSONSerialization.jsonObject(with: saved) as? NSDictionary,
      try JSONSerialization.jsonObject(with: Data(contentsOf: fixture)) as? NSDictionary)
    project.undo()
    try project.save()
    XCTAssertEqual(project.files[metaFile], try Project(root: root).files[metaFile])
    XCTAssertEqual(actor.slots, 4)
    XCTAssertEqual(actor.hitbox, [4, 4, 8, 8])
    XCTAssertEqual(try project.pixels(3).count, 256)
    XCTAssertThrowsError(try project.artChange(tile: 0, points: [[256, 0]]))
    XCTAssertThrowsError(try project.artPacket(0, selection: [256]))
    let proposal = try project.artPacket(0, selection: [255])
    try proposal.receive?("[[255,3]]")
    try project.apply(XCTUnwrap(project.pending))
    XCTAssertEqual(try project.pixels(0)[255], 3)
    XCTAssertEqual(try project.pixels(3), actor.shades(3))
    let png = try project.exportFrame()
    XCTAssertEqual(Array(png[16..<24]), [0, 0, 0, 16, 0, 0, 0, 16])
    project.undo()
    XCTAssertFalse(project.dirty)
    project.undo(true)
    var resized = try XCTUnwrap(project.metasprite)
    XCTAssertThrowsError(try resized.resize(80, 144))
    XCTAssertThrowsError(try resized.resize(0, 8))
    try resized.resize(16, 24)
    resized.ticks = 10
    project.selectedPixels = [255]
    try project.apply(project.characterChange(resized, "Resize"))
    XCTAssertTrue(project.selectedPixels.isEmpty)
    XCTAssertEqual(project.metasprite?.hitbox, [4, 8, 8, 8])
    XCTAssertEqual(try project.pixels(0)[319], 3)
    XCTAssertEqual(Array(try project.exportFrame()[16..<24]), [0, 0, 0, 16, 0, 0, 0, 24])
    project.tile = 3
    resized.frames.removeLast()
    try project.apply(project.characterChange(resized, "Remove"))
    XCTAssertEqual(project.tile, 2)
    project.undo()
    try project.save()
    let reopened = try Project(root: root)
    XCTAssertEqual(try reopened.pixels(0), try project.pixels(0))
    XCTAssertEqual(reopened.metasprite?.ticks, 10)
    resized.hitbox[0] = Int.max
    XCTAssertThrowsError(try project.characterChange(resized, "Invalid"))
  }

  @MainActor func testRuleScopes() throws {
    let fm = FileManager.default
    let template = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("examples/pressure-plate-rom/templates")
    let root = try PrivateFiles.folder("StudioTests").appendingPathComponent(UUID().uuidString)
    try fm.createDirectory(at: root, withIntermediateDirectories: false)
    defer { try? fm.removeItem(at: root) }
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    for path in [worldFile, "src/game.rs", interactionFile] {
      let dest = root.appendingPathComponent(path)
      try fm.createDirectory(
        at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
      try fm.copyItem(at: template.appendingPathComponent("relay/" + path), to: dest)
    }
    XCTAssertTrue(Tools.starters.contains("relay-rules"))
    let plain = try Project(root: root)
    XCTAssertFalse(plain.hasRules)
    XCTAssertEqual(plain.source, "src/game.rs")
    try fm.removeItem(at: root.appendingPathComponent(interactionFile))
    for path in [rulesFile, interactionFile] {
      try fm.copyItem(
        at: template.appendingPathComponent("relay-rules/" + path),
        to: root.appendingPathComponent(path))
    }
    let p = try Project(root: root)
    let original = p.files
    XCTAssertTrue(p.hasRules)
    XCTAssertEqual(p.source, rulesFile)
    p.room = 8
    p.slot = 4
    XCTAssertNil(p.ruleSelection)
    p.slot = 7
    let door = try XCTUnwrap(p.ruleSelection)
    XCTAssertEqual(door.fields.target, "Crown")
    XCTAssertEqual(door.route, "Lens (ID 8) → Crown (ID 9)")
    p.showRule()
    XCTAssertEqual(p.selectedLink, RuleFunction.requirement.link)
    p.propose()
    let gate = try XCTUnwrap(p.evidence)
    XCTAssertTrue(gate.facts.contains("room ID 8, target room ID 9"))
    XCTAssertTrue(gate.facts.contains("fn requirement("))
    XCTAssertFalse(gate.facts.contains("fn interaction("))
    let editor = RuleSourceEditor.Coordinator(p)
    let view = NSTextView()
    editor.update(view)
    XCTAssertEqual(
      (view.string as NSString).substring(with: view.selectedRange()), "fn requirement(")
    view.setSelectedRange(NSRange(location: 0, length: 0))
    editor.update(view)
    XCTAssertEqual(view.selectedRange().location, 0)
    p.showRule()
    editor.update(view)
    XCTAssertEqual(
      (view.string as NSString).substring(with: view.selectedRange()), "fn requirement(")
    XCTAssertEqual(p.files, original)
    XCTAssertFalse(p.dirty)
    XCTAssertEqual(RuleFields.effect("switch"), "Toggle")
    XCTAssertEqual(RuleFields.effect("pickup"), "Grant")
    XCTAssertEqual(RuleFields.effect("npc"), "Grant")
    XCTAssertEqual(RuleFields.effect("beacon"), "Must be off")
    XCTAssertEqual(RuleFields.effect("door"), "Must be off")
    XCTAssertEqual(
      door.fields.summary("door"), "Must be on: 1, 2, 6 · Must be off: 3, 4, 5, 7, 8 · Enter Crown")
    var exit = door.fields
    exit.target = "Missing"
    XCTAssertThrowsError(try p.interactionChange(door, fields: exit.json()))
    exit.target = "Dock"
    XCTAssertEqual(try p.interactionChange(door, fields: exit.json()).paths, [worldFile])
    exit.need = exit.give
    XCTAssertThrowsError(try p.interactionChange(door, fields: exit.json()))

    // Inserting a Unicode comment must not move the next jump into a different function.
    view.delegate = editor
    view.insertText("// Lamp 💡\n", replacementRange: NSRange(location: 0, length: 0))
    XCTAssertTrue(p.dirty)
    XCTAssertTrue(p.text(rulesFile).hasPrefix("// Lamp 💡\n"))
    p.showRule()
    editor.update(view)
    XCTAssertEqual(
      (view.string as NSString).substring(with: view.selectedRange()), "fn requirement(")
    p.undo()
    editor.update(view)
    XCTAssertEqual(p.files, original)
    XCTAssertEqual(view.string, p.text(rulesFile))
    p.slot = 6
    let keeper = try XCTUnwrap(p.ruleSelection)
    p.showRule()
    XCTAssertEqual(p.selectedLink, RuleFunction.interaction.link)
    XCTAssertNil(keeper.route)
    XCTAssertEqual(keeper.fields.need, 3)
    XCTAssertEqual(keeper.fields.give, 32)
    p.askInteraction(keeper)
    let packet = try XCTUnwrap(p.evidence)
    XCTAssertTrue(packet.facts.contains("MY LENS IS YOURS"))
    XCTAssertFalse(packet.facts.contains("FIND THE KEEPER"))
    XCTAssertEqual(Set(packet.attachments.keys), ["rules::requirement", "rules::interaction"])
    let receive = try XCTUnwrap(packet.receive)
    var fields = keeper.fields
    XCTAssertThrowsError(try receive(fields.json()))
    fields.text = "TRY AGAIN|READY"
    fields.need = 1
    XCTAssertThrowsError(try receive("{\"x\":9," + fields.json().dropFirst()))
    XCTAssertNil(p.pending)
    p.room = 0
    p.slot = 0
    try receive(fields.json())
    let edit = try XCTUnwrap(p.pending)
    XCTAssertEqual(p.files, original)
    XCTAssertEqual(edit.paths, [worldFile])
    XCTAssertTrue(edit.description.contains("Lens"))
    try p.apply(edit)
    XCTAssertThrowsError(try receive(fields.json()))
    try p.save()
    let reopened = try Project(root: root)
    reopened.room = 8
    reopened.slot = 6
    XCTAssertEqual(reopened.ruleSelection?.fields, fields)
    XCTAssertEqual(reopened.files[rulesFile], original[rulesFile])
    p.undo()
    try p.save()
    XCTAssertEqual(p.files, original)
    p.room = 8
    p.slot = 6
    p.showRule(.interaction)
    p.propose()
    let shared = try XCTUnwrap(p.evidence)
    XCTAssertTrue(shared.facts.contains("Shared Rust"))
    XCTAssertTrue(shared.facts.contains("room ID 8"))
    XCTAssertFalse(shared.facts.contains("fn requirement("))
    XCTAssertEqual(shared.attachments["Selected object fields"], try keeper.fields.json())
    let source = p.text(rulesFile)
    let function = try XCTUnwrap(packet.attachments["rules::interaction"])
    let changed = function.replacingOccurrences(of: ".play(CONFIRM)", with: ".silent()")
    p.slot = 7
    let reply = try XCTUnwrap(shared.receive)
    XCTAssertThrowsError(try reply(changed + "\nfn unrelated() {}"))
    XCTAssertThrowsError(
      try reply(changed.replacingOccurrences(of: "fn interaction(", with: "fn wrong(")))
    try reply(changed + "\n")
    let proposal = try XCTUnwrap(p.pending)
    XCTAssertEqual(proposal.paths, [rulesFile])
    XCTAssertTrue(proposal.description.contains("placements"))
    p.trusted = true
    try p.apply(proposal)
    XCTAssertFalse(p.trusted)
    XCTAssertThrowsError(try shared.receive?(changed))
    try p.save()
    let result = try Project(root: root)
    XCTAssertEqual(result.text(rulesFile), source.replacingOccurrences(of: function, with: changed))
    XCTAssertEqual(result.files[worldFile], original[worldFile])
    XCTAssertEqual(result.files[interactionFile], original[interactionFile])
    XCTAssertThrowsError(
      try ruleRange((source + source).components(separatedBy: "\n"), anchor: "fn interaction("))
    XCTAssertThrowsError(
      try ruleRange(["fn interaction() {}", "fn other() {", "}"], anchor: "fn interaction("))
    try fm.removeItem(at: root.appendingPathComponent(rulesFile))
    try fm.createSymbolicLink(
      at: root.appendingPathComponent(rulesFile),
      withDestinationURL: template.appendingPathComponent("relay-rules/" + rulesFile))
    XCTAssertThrowsError(try Project(root: root))
  }

  @MainActor func testRuleChecksAndNavigation() throws {
    guard let path = ProcessInfo.processInfo.environment["STUDIO_TEST_CLI"] else {
      throw XCTSkip("Requires the native CLI and host Cargo.")
    }
    let cli = URL(fileURLWithPath: path)
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    for name in ["relay", "relay-rules"] {
      let game = root.appendingPathComponent(name)
      _ = try Run.execute(cli, ["new", "--template", name, game.path], showErrors: true)
      let p = try Project(root: game)
      XCTAssertTrue(p.canTestRules)
      func check(_ run: String) throws -> (Data, String) {
        let dir = root.appendingPathComponent(run + name)
        let inputs = try BuildInputs(game)
        try inputs.stage(in: dir)
        let output = try Run.execute(cli, RuleReport.arguments, directory: dir, showErrors: true)
        XCTAssertEqual(try BuildInputs(dir).digest, inputs.digest)
        return (output, inputs.digest)
      }
      let (valid, original) = try check("valid")
      try p.acceptRules(valid, inputs: original, submitted: p.revision)
      XCTAssertEqual(p.ruleResult?.report.checks, 9216)
      XCTAssertThrowsError(try p.followRuleFailure(source: false))
      let suiteURL = game.appendingPathComponent(RuleReport.file)
      try FileManager.default.createDirectory(
        at: suiteURL.deletingLastPathComponent(), withIntermediateDirectories: true)
      let suite = """
        {"version":1,"cases":[
          {"room":0,"x":17,"y":9,"expect":{"kind":"door","target":1,"locked_period":950}},
          {"room":8,"x":13,"y":9,"expect":{"kind":"keeper","power":3,"after":35,"period":1790}}
        ]}
        """
      let cases = Data(suite.utf8)
      try cases.write(to: suiteURL)
      let (pass, digest) = try check("suite")
      // An older CLI may return a valid parity report even when it ignores the suite.
      XCTAssertThrowsError(
        try p.acceptRules(valid, inputs: digest, submitted: p.revision, suite: cases))
      try p.acceptRules(pass, inputs: digest, submitted: p.revision, suite: cases)
      XCTAssertEqual(p.ruleResult?.report.observations, 513)
      for (value, expected, keeper) in [("1790", "1900", true), ("950", "900", false)] {
        let bad = Data(suite.replacingOccurrences(of: value, with: expected).utf8)
        try bad.write(to: suiteURL)
        let (failure, inputs) = try check(expected)
        try p.acceptRules(failure, inputs: inputs, submitted: p.revision, suite: bad)
        let issue = try XCTUnwrap(p.ruleResult?.report)
        XCTAssertFalse(issue.passed)
        XCTAssertEqual(issue.isKeeper, keeper)
        XCTAssertTrue(issue.message.contains(expected) && issue.message.contains(value))
        try p.followRuleFailure(source: false)
        XCTAssertEqual(p.room, keeper ? 8 : 0)
        XCTAssertEqual(p.slot, keeper ? 6 : 4)
        try p.followRuleFailure(source: true)
        XCTAssertEqual(p.source, name == "relay" ? interactionFile : rulesFile)
        let editor = NSTextView()
        RuleSourceEditor.Coordinator(p).update(editor)
        XCTAssertEqual(
          (editor.string as NSString).substring(with: editor.selectedRange()),
          name == "relay" ? "fn interact(" : "fn interaction(")
      }
      let dock = Data(
        suite.replacingOccurrences(
          of: #""target":1"#, with: #""target":1,"require_on":[1],"require_off":[4]"#
        ).utf8)
      try dock.write(to: suiteURL)
      let (gate, gateInputs) = try check("gate")
      try p.acceptRules(gate, inputs: gateInputs, submitted: p.revision, suite: dock)
      let mismatch = try XCTUnwrap(p.ruleResult?.report)
      XCTAssertEqual(mismatch.version, 2)
      XCTAssertFalse(mismatch.passed)
      XCTAssertEqual(mismatch.expectation?.interaction, false)
      XCTAssertEqual(mismatch.expectation?.target, 1)
      XCTAssertTrue(mismatch.message.contains("cleared masks"))
      p.room = 1
      try p.followRuleFailure(source: false)
      XCTAssertEqual(p.room, 0)
      XCTAssertEqual(p.slot, 4)
      XCTAssertEqual(p.cell, 197)
      try p.followRuleFailure(source: true)
      let gateEditor = NSTextView()
      RuleSourceEditor.Coordinator(p).update(gateEditor)
      XCTAssertEqual(
        (gateEditor.string as NSString).substring(with: gateEditor.selectedRange()),
        name == "relay" ? "fn powered(" : "fn requirement(")
      try FileManager.default.removeItem(at: suiteURL)
      XCTAssertThrowsError(try p.followRuleFailure(source: true))
      XCTAssertNil(p.ruleResult)
      let oldRevision = p.revision
      var world = try XCTUnwrap(
        JSONSerialization.jsonObject(with: XCTUnwrap(p.files[worldFile])) as? [String: Any])
      var rooms = try XCTUnwrap(world["rooms"] as? [[String: Any]])
      rooms.swapAt(0, 4)
      world["rooms"] = rooms
      p.edit(try JSONSerialization.data(withJSONObject: world), file: worldFile)
      XCTAssertNil(p.ruleResult)
      let gameSource = "src/game.rs"
      let faulty = p.text(gameSource).replacingOccurrences(
        of: "_ => self.powered(obj),", with: "_ => self.save_id() == 0 || self.powered(obj),")
      p.edit(Data(faulty.utf8), file: gameSource)
      try p.save()
      XCTAssertThrowsError(try p.acceptRules(valid, inputs: original, submitted: oldRevision))
      let (failure, inputs) = try check("broken")
      try p.acceptRules(failure, inputs: inputs, submitted: p.revision)
      let error = try XCTUnwrap(p.ruleResult?.report)
      XCTAssertFalse(error.passed)
      XCTAssertTrue(error.message.contains("Dock → Intake"))
      XCTAssertEqual(error.door?.target, 1)
      p.room = 1
      try p.followRuleFailure(source: false)
      XCTAssertEqual(p.section, .room)
      XCTAssertEqual(p.room, 4)
      XCTAssertEqual(p.slot, 4)
      XCTAssertEqual(p.cell, 197)
      p.room = 2
      try p.followRuleFailure(source: true)
      XCTAssertEqual(p.section, .code)
      XCTAssertEqual(p.room, 4)
      XCTAssertEqual(p.source, name == "relay" ? interactionFile : rulesFile)
      let view = NSTextView()
      RuleSourceEditor.Coordinator(p).update(view)
      XCTAssertEqual(
        (view.string as NSString).substring(with: view.selectedRange()),
        name == "relay" ? "fn powered(" : "fn requirement(")
      XCTAssertFalse(p.dirty)
      try Data("// changed".utf8).write(to: game.appendingPathComponent(gameSource))
      XCTAssertThrowsError(try p.followRuleFailure(source: false))
      XCTAssertNil(p.ruleResult)
    }
  }

  @MainActor func testRuleRouteAndHandoff() throws {
    let env = ProcessInfo.processInfo.environment
    let fm = FileManager.default
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? fm.removeItem(at: root) }
    let game = root.appendingPathComponent("beacon")
    let stage: URL
    let intakeIndex: Int
    if let folder = env["STUDIO_RULES_FIXTURE"] {
      // The clean installation has already built and replayed this exact cartridge.
      // Treat its files as read-only. Mutations below belong to our private copy.
      stage = URL(fileURLWithPath: folder)
      try BuildInputs(stage).stage(in: game)
      intakeIndex = 1
    } else if let path = env["STUDIO_TEST_CLI"] {
      let cli = URL(fileURLWithPath: path)
      _ = try Run.execute(cli, ["new", "--template", "relay-rules", game.path], showErrors: true)
      // Move both ends of the lift before building. Pocket and the author use
      // permanent IDs, while Studio selects by position in the current draft.
      let worldURL = game.appendingPathComponent(worldFile)
      var world = try XCTUnwrap(
        JSONSerialization.jsonObject(with: Data(contentsOf: worldURL)) as? [String: Any])
      var rooms = try XCTUnwrap(world["rooms"] as? [[String: Any]])
      rooms.swapAt(1, 2)
      intakeIndex = 2
      world["rooms"] = rooms
      try JSONSerialization.data(withJSONObject: world).write(to: worldURL)
      stage = root.appendingPathComponent("stage")
      try BuildInputs(game).stage(in: stage)
      _ = try Run.execute(
        cli, ["test", "tests/route.json"], directory: stage, timeout: 240, showErrors: true)
    } else {
      throw XCTSkip("Needs a clean-install fixture or the built CLI and target kit.")
    }
    let project = try Project(root: game)
    XCTAssertTrue(project.hasRules)
    let inputs = try BuildInputs(game)
    XCTAssertEqual(try BuildInputs(stage).digest, inputs.digest)
    let id = UUID()
    let live = PrivateFiles.base.appendingPathComponent("Live/" + id.uuidString)
    defer { try? fm.removeItem(at: live) }
    let revision = try inputs.publish(stage, id: id)
    let record = try JSONDecoder().decode(
      BuildMap.Receipt.self, from: SourceFile.read("receipt.json", in: live).bytes)
    func observation(room: Int) throws -> Observation {
      let fields: [String: Any] = [
        "room_id": ["type": "u8", "value": room], "power": ["type": "u8", "value": 3],
        "dialogue": ["type": "u8", "value": 0], "room_lifetime": ["type": "u16", "value": 10],
      ]
      let json: [String: Any] = [
        "game": ["available": true, "objects": ["game": fields]], "version": 1, "frame": 24,
        "first": 1, "cycle": 2000, "buttons": 0, "session": "a", "run": "b", "engine": "test",
        "rom": record.rom, "descriptor": record.descriptor,
      ]
      return try JSONDecoder().decode(
        Observation.self, from: JSONSerialization.data(withJSONObject: json))
    }
    let state = try observation(room: 8)
    let map = try BuildMap(authorized: live, for: state)
    let keeper = try XCTUnwrap(map.targets.first { $0.id == "placement.8.6" })
    XCTAssertEqual(keeper.bounds(state), CGRect(x: 104, y: 72, width: 8, height: 8))
    XCTAssertTrue(map.targets.allSatisfy { $0.room == "Lens" })
    XCTAssertTrue(keeper.summary(state).contains("Grant: 6"))
    let capture = Capture(state: state, rgb: Data(repeating: 0, count: 160 * 144 * 3))
    let question = try Evidence.paused(
      capture, target: keeper, map: map, region: .zero, history: [state])
    XCTAssertTrue(question.facts.contains("game.power = 3"))
    XCTAssertTrue(try XCTUnwrap(question.attachments["rules::interaction"]).contains(".otherwise("))
    XCTAssertFalse(
      try XCTUnwrap(question.attachments["rules::requirement"]).contains("fn interaction("))
    let handoff = Handoff(
      nonce: UUID(), created: Date(), capture: capture, selection: keeper.id,
      revision: revision, symbol: "rules::interaction", liveID: id)
    project.launches[id] = revision
    let entrance = Capture(state: try observation(room: 1), rgb: capture.rgb)
    let intake = try BuildMap(authorized: live, for: entrance.state)
    let door = try XCTUnwrap(intake.targets.first { $0.id == "placement.1.5" })
    for symbol in [nil, "rules::interaction"] as [String?] {
      let packet = Handoff(
        nonce: UUID(), created: Date(), capture: entrance, selection: door.id,
        revision: revision, symbol: symbol, liveID: id)
      try project.focus(packet, map: intake)
      XCTAssertEqual(project.room, intakeIndex)
      XCTAssertEqual(project.slot, 5)
      XCTAssertEqual(project.ruleSelection?.route, "Intake (ID 1) → Turbine (ID 2)")
      XCTAssertEqual(project.selectedLink?.symbol, symbol ?? "rules::requirement")
      project.propose()
      let proposal = try XCTUnwrap(project.evidence)
      XCTAssertTrue(proposal.facts.contains("room ID 1, target room ID 2"))
      XCTAssertNotNil(proposal.image)
    }
    try project.focus(handoff, map: map)
    XCTAssertEqual(project.room, 8)
    XCTAssertEqual(project.slot, 6)
    XCTAssertEqual(project.source, rulesFile)
    XCTAssertEqual(project.selectedLink?.symbol, "rules::interaction")
    project.propose()
    XCTAssertNotNil(project.evidence?.image)
    XCTAssertTrue(
      try XCTUnwrap(project.evidence?.attachments["Pocket state"]).contains("Lamps on: 1, 2"))
    project.askInteraction(try XCTUnwrap(project.ruleSelection))
    XCTAssertNotNil(project.evidence?.image)
    project.slot = 7
    project.propose()
    XCTAssertNil(project.evidence?.image)
    XCTAssertNil(project.evidence?.attachments["Pocket state"])
    project.slot = 6
    let selection = try XCTUnwrap(project.ruleSelection)
    var changed = selection.fields
    changed.need = 1
    try project.apply(project.interactionChange(selection, fields: changed.json()))
    try project.save()
    XCTAssertThrowsError(try project.focus(handoff, map: map))
    if env["STUDIO_RULES_FIXTURE"] == nil, let cli = env["STUDIO_TEST_CLI"] {
      let edited = root.appendingPathComponent("edited")
      try BuildInputs(game).stage(in: edited)
      _ = try Run.execute(
        URL(fileURLWithPath: cli), ["test", "tests/route.json"],
        directory: edited, timeout: 240, showErrors: true)
    }
    project.undo()
    try project.save()
    try project.focus(handoff, map: map)
    try Data("// external".utf8).write(to: game.appendingPathComponent(rulesFile))
    XCTAssertThrowsError(try project.focus(handoff, map: map))
    try Data("// tampered".utf8).write(to: map.source.appendingPathComponent(rulesFile))
    XCTAssertThrowsError(try map.excerpt(keeper.links[0]))
  }

  @MainActor func testStarterReceipt() throws {
    guard let path = ProcessInfo.processInfo.environment["STUDIO_TEST_CLI"] else {
      throw XCTSkip("Run with the built native CLI and target kit.")
    }
    let cli = URL(fileURLWithPath: path)
    let fm = FileManager.default
    let root = try PrivateFiles.folder("StudioTests").appendingPathComponent(UUID().uuidString)
    defer { try? fm.removeItem(at: root) }
    let game = root.appendingPathComponent("layers")
    try fm.createDirectory(at: root, withIntermediateDirectories: false)
    _ = try Run.execute(cli, ["new", "--template", "layers", game.path], showErrors: true)
    let receipt = try BuildInputs(game)
    let stage = root.appendingPathComponent("stage")
    try receipt.stage(in: stage)
    let result = try Run.execute(
      cli, ["stats", "--scenario", "tests/smoke.json", "--json"], directory: stage)
    let report = try XCTUnwrap(CartridgeReport.read(result))
    XCTAssertEqual(report.mode, "inspection")
    let after = try BuildInputs(stage)
    XCTAssertEqual(
      after.digest, receipt.digest,
      Set(after.files.keys).union(receipt.files.keys).filter {
        after.files[$0] != receipt.files[$0]
      }.joined(separator: ", "))
    XCTAssertEqual(try BuildInputs(game).digest, receipt.digest)
    let id = UUID()
    let live = PrivateFiles.base.appendingPathComponent("Live/" + id.uuidString)
    defer { try? fm.removeItem(at: live) }
    let revision = try receipt.publish(stage, id: id)
    let record = try JSONDecoder().decode(
      BuildMap.Receipt.self, from: SourceFile.read("receipt.json", in: live).bytes)
    let gameState: [String: Any] = [
      "available": true,
      "objects": [
        "game": [
          "x": ["type": "u8", "value": 3], "y": ["type": "u8", "value": 9],
          "room": ["type": "u8", "value": 0],
          "trigger": ["type": "bool", "value": false],
        ]
      ],
    ]
    let json: [String: Any] = [
      "game": gameState, "version": 1, "frame": 24, "first": 1, "cycle": 2000, "buttons": 0,
      "session": "a", "run": "b", "engine": "test", "rom": record.rom,
      "descriptor": record.descriptor,
    ]
    let state = try JSONDecoder().decode(
      Observation.self, from: JSONSerialization.data(withJSONObject: json))
    let map = try BuildMap(authorized: live, for: state)
    XCTAssertEqual(map.liveID, id)
    let hits = map.targets.filter { $0.bounds(state)?.contains(CGPoint(x: 24, y: 72)) == true }
    XCTAssertEqual(hits.map(\.name), ["Player", "Door"])
    let capture = Capture(state: state, rgb: Data(repeating: 0, count: 160 * 144 * 3))
    let handoff = Handoff(
      nonce: UUID(), created: Date(), capture: capture, selection: hits.last!.id,
      revision: revision, symbol: "Room::step", liveID: id)
    let studio = StudioApp()
    defer { for w in NSApp.windows where w.delegate === studio { w.close() } }
    let project = try studio.show(game)
    project.launches[id] = revision
    let other = try studio.show(stage)
    let draft = Data("// unsaved work".utf8)
    other.edit(draft, file: "src/game.rs")
    other.zoom = 1.5
    try studio.focusLive(handoff)
    XCTAssertTrue(try studio.show(game) === project)
    XCTAssertEqual(project.actor?.kind, "door")
    XCTAssertEqual(project.captured?.capture.rgb, capture.rgb)
    XCTAssertEqual(project.selectedLink?.symbol, "Room::step")
    XCTAssertEqual(other.files["src/game.rs"], draft)
    XCTAssertEqual(other.zoom, 1.5)
    XCTAssertTrue(other.dirty)
    let invalid = Handoff(
      nonce: UUID(), created: Date(), capture: capture, selection: handoff.selection,
      revision: revision, symbol: "removed symbol", liveID: id)
    XCTAssertThrowsError(try studio.focusLive(invalid))
    XCTAssertEqual(project.selectedLink?.symbol, "Room::step")
    other.undo()
    try Data("externally changed".utf8).write(to: game.appendingPathComponent("src/extra.rs"))
    XCTAssertThrowsError(try project.focus(handoff, map: map))
    var mismatch = json
    mismatch["run"] = "other"
    let otherRun = try JSONDecoder().decode(
      Observation.self, from: JSONSerialization.data(withJSONObject: mismatch))
    XCTAssertFalse(state.sameRun(as: otherRun))
    mismatch["rom"] = String(repeating: "0", count: 64)
    let unrelated = try JSONDecoder().decode(
      Observation.self, from: JSONSerialization.data(withJSONObject: mismatch))
    XCTAssertThrowsError(try BuildMap(authorized: live, for: unrelated))
  }
  @MainActor func testIsolatedRepair() async throws {
    guard let name = ProcessInfo.processInfo.environment["STUDIO_DEMO_DIR"] else {
      throw XCTSkip("Needs private door builds and the offline Linux preview image.")
    }
    let target = URL(fileURLWithPath: name)
    let builds = target.appendingPathComponent("GE03/Builds")
    let fm = FileManager.default
    let urls = try fm.contentsOfDirectory(at: builds, includingPropertiesForKeys: nil)
    let faulty = try XCTUnwrap(urls.first { $0.lastPathComponent.hasPrefix("aacf") })
    let normal = try XCTUnwrap(urls.first { $0.lastPathComponent.hasPrefix("4698") })
    let receipt = try JSONDecoder().decode(
      BuildMap.Receipt.self, from: SourceFile.read("receipt.json", in: faulty).bytes)
    let game = Observation.Published(available: true, game_update: 14, objects: nil)
    let state = Observation(
      version: 1, session: "session", run: "a", engine: "fixture", rom: receipt.rom,
      descriptor: receipt.descriptor, frame: 16, first: 1, cycle: 1, buttons: 0, game: game)
    let capture = Capture(state: state, rgb: Data(repeating: 0, count: 160 * 144 * 3))
    let packet = Handoff(
      nonce: UUID(), created: Date(), capture: capture, selection: "door",
      revision: receipt.revision, symbol: "Display write")
    let path = "examples/pressure-plate-rom/src/lib.rs"
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? fm.removeItem(at: root) }
    try fm.createDirectory(
      at: root.appendingPathComponent("examples/pressure-plate-rom/src"),
      withIntermediateDirectories: true)
    try Data("rgb-inspection-copy-v1\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    let bytes = try SourceFile.read("snapshot/" + path, in: faulty).bytes
    try bytes.write(to: root.appendingPathComponent(path))
    let p = try Project(root: root)
    p.selectedLink = SourceLink(file: path, symbol: "Display write", anchor: "let writes = [")
    p.propose()
    let receive = try XCTUnwrap(p.evidence?.receive)
    try receive("            let count = if was_open == room.door_open { 2 } else { 3 };")
    let proposal = try XCTUnwrap(p.pending)
    XCTAssertEqual(proposal.after[path], try SourceFile.read("snapshot/" + path, in: normal).bytes)
    let image = try String(contentsOf: target.appendingPathComponent("GE13/image"), encoding: .utf8)
      .trimmingCharacters(in: .whitespacesAndNewlines)
    let recording = target.appendingPathComponent("GE03/Replays/" + receipt.rom)
    let result = try await Task.detached {
      try PreviewResult.compare(
        proposal, build: faulty, capture: packet, recording: recording, imageID: image)
    }.value
    XCTAssertTrue(result.passed)
    XCTAssertNotEqual(result.before, result.after)
    XCTAssertTrue(result.budget.contains("frames 1–56"))
    XCTAssertFalse(result.budget.contains("unknown"))
    // Delay only the first latch write by one VBlank. A comparison must follow
    // the transition on each run rather than sampling a fixed reference frame.
    let source = String(decoding: try XCTUnwrap(proposal.after[path]), as: UTF8.self)
    let delayed = source.replacingOccurrences(
      of: "let count = if was_open",
      with:
        "if was_open != room.door_open { display(&mut port, &[]); }\n            let count = if was_open"
    )
    let later = try p.change("Delay one update", [path: Data(delayed.utf8)])
    let shifted = try await Task.detached {
      try PreviewResult.compare(
        later, build: faulty, capture: packet, recording: recording, imageID: image)
    }.value
    XCTAssertTrue(shifted.passed)
    XCTAssertTrue(shifted.summary.contains("16 → 17"), shifted.summary)
    XCTAssertEqual(shifted.after, result.after)
    XCTAssertEqual(p.files[path], bytes)
    try p.verifyDisk()
  }
}

extension StudioTests {
  @MainActor private func objectFixture(_ root: URL, settings: Bool = true) throws -> Project {
    let templates = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("examples/pressure-plate-rom/templates")
    let fm = FileManager.default
    try fm.createDirectory(at: root, withIntermediateDirectories: true)
    try Data("rgb-starter-v2\n".utf8).write(to: root.appendingPathComponent(".rgb-project"))
    var entries = [
      worldFile: "objects/" + worldFile, "src/game.rs": "objects/src/game.rs",
      rulesFile: "relay-rules/" + rulesFile, interactionFile: "relay-rules/" + interactionFile,
    ]
    if settings { entries[settingsFile] = "objects/settings.json" }
    for (file, source) in entries {
      let dest = root.appendingPathComponent(file)
      try fm.createDirectory(
        at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
      try fm.copyItem(at: templates.appendingPathComponent(source), to: dest)
    }
    return try Project(root: root)
  }
  @MainActor func testLibraryLayout() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let p = try objectFixture(root)
    p.addTestCell()
    p.reveal("instance:local")
    p.nav.expanded.formUnion(p.index.org.folders.map { "folder:" + $0.id })
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 1160, height: 740),
      styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    defer { window.close() }
    let view = NSHostingView(
      rootView: Workspace(project: p).background(Color(nsColor: .windowBackgroundColor)))
    window.contentView = view
    let initial = p.files
    for mode in [LibraryNavigation.Mode.room, .world, .dialogue] {
      p.nav.mode = mode
      view.layoutSubtreeIfNeeded()
      RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.12))
      XCTAssertLessThanOrEqual(view.fittingSize.width, 1160)
      if let folder = ProcessInfo.processInfo.environment["STUDIO_UI_EVIDENCE"] {
        let rep = try XCTUnwrap(view.bitmapImageRepForCachingDisplay(in: view.bounds))
        view.cacheDisplay(in: view.bounds, to: rep)
        let url = URL(fileURLWithPath: folder).appendingPathComponent("\(mode).png")
        try rep.representation(using: .png, properties: [:])?.write(
          to: url, options: .withoutOverwriting)
      }
    }
    XCTAssertEqual(p.files, initial)
  }

  @MainActor func testLinkedObjectDraftAndScope() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let p = try objectFixture(root)
    XCTAssertTrue(Tools.starters.contains("objects"))
    XCTAssertTrue(p.linked)
    XCTAssertTrue(p.index.warnings.isEmpty, p.index.warnings.joined())
    let initial = p.files
    XCTAssertNil(p.index.deletionBlocks["sprite:cell"])
    p.stroke([[186, 12], [187, 13]])
    XCTAssertEqual(p.index.terrainUses["cell"]?[0], 2)
    XCTAssertNotNil(p.index.deletionBlocks["sprite:cell"])
    p.modifyEntry(try XCTUnwrap(p.index.entries["sprite:cell"]), name: nil)
    XCTAssertNil(p.pending)
    XCTAssertNotNil(p.world?.sprites?.first { $0.id == "cell" })
    p.undo()
    XCTAssertNil(p.index.deletionBlocks["sprite:cell"])
    XCTAssertEqual(p.files, initial)
    let folder = try XCTUnwrap(p.index.org.folders.first { $0.name == "Items" })
    let item: [String: Any] = [
      "id": "cell-object", "name": "Power Cell", "kind": "pickup", "sprite": "cell",
      "defaults": ["need": 0, "give": 1, "text": "POWER CELL", "locked": ""] as [String: Any],
    ]
    try p.apply(
      p.libraryChange("Create", "create", ["item": item], file: ("object:cell-object", folder.id)))
    XCTAssertEqual(p.index.paths["object:cell-object"], "Objects › Items › Power Cell")
    XCTAssertNil(p.index.uses["cell-object"])
    let cell = try XCTUnwrap(p.world?.definitions?.first { $0.id == "cell-object" })
    XCTAssertEqual(p.cellDescription(0), "Wall")
    XCTAssertEqual(p.cellDescription(182), "Player start")
    XCTAssertNotNil(p.placementIssue(0, cell))
    XCTAssertNotNil(p.placementIssue(182, cell))
    XCTAssertNil(p.placementIssue(186, cell))
    p.startPlacement("cell-object")
    for i in 0...1 {
      p.choose("room:\(i)")
      p.activateCell(186)
    }
    XCTAssertEqual(p.index.uses["cell-object"]?.count, 2, p.status)
    let u = try XCTUnwrap(p.selectedUse)
    XCTAssertEqual(u.room, 1)
    XCTAssertNotNil(p.placementIssue(186, cell))
    XCTAssertNotNil(p.placementIssue(228, cell))
    XCTAssertEqual(p.cellDescription(228), "Sentry patrol")
    for pos in [0, 182, 186, 228] {
      let old = p.files
      p.activateCell(pos)
      XCTAssertEqual(p.files, old)
      XCTAssertThrowsError(
        try p.libraryChange("Move", "position", ["id": "exit1", "x": pos % 20, "y": pos / 20]))
    }
    let d = try XCTUnwrap(p.definition)
    let local = try p.fieldChange(d, u, "override", ["text": "BACKUP CELL"])
    p.choose("room:0")
    XCTAssertThrowsError(try p.apply(local))
    p.choose("instance:" + u.id)
    try p.apply(local)
    let shared = try p.fieldChange(d, nil, "defaults", ["text": "CELL FOUND"])
    XCTAssertTrue(shared.description.contains("1 instance(s) change · 1 keep"))
    try p.apply(shared)
    XCTAssertEqual(p.world?.rooms[0].objects?.last?.text, "CELL FOUND")
    XCTAssertEqual(p.selectedUse?.actor.text, "BACKUP CELL")
    XCTAssertEqual(try SourceFile.read(worldFile, in: root).bytes, initial[worldFile])
    try p.save()
    let q = try Project(root: root)
    q.reveal("instance:" + u.id)
    let current = try XCTUnwrap(q.definition)
    try q.apply(q.fieldChange(current, q.selectedUse, "reset", ["text": ""]))
    XCTAssertEqual(q.actor?.text, "CELL FOUND")
    q.undo()
    XCTAssertEqual(q.actor?.text, "BACKUP CELL")
    q.undo(true)
    XCTAssertEqual(q.actor?.text, "CELL FOUND")
    q.undo()
    q.askDefaults(current, "text")
    let packet = try XCTUnwrap(q.evidence)
    XCTAssertThrowsError(try packet.receive?(#"{"text":"GO","give":3}"#))
    try packet.receive?(#"{"text":"READY"}"#)
    let pending = try XCTUnwrap(q.pending)
    q.updateSettings { $0.actorsLocked = true }
    XCTAssertThrowsError(try q.apply(pending))
    XCTAssertThrowsError(try q.fieldChange(current, nil, "defaults", ["text": "GO"]))
    q.undo()
    try q.apply(
      q.libraryChange("Unique", "unique", ["id": u.id, "newID": "unique", "name": "Backup"]))
    XCTAssertEqual(q.selectedUse?.id, u.id)
    XCTAssertEqual(q.definition?.defaults.text, "BACKUP CELL")
    XCTAssertEqual(q.actor?.overrides?.values.count, 0)
    XCTAssertThrowsError(
      try q.libraryChange("Delete", "delete", ["id": "unique", "collection": "definitions"]))
    q.reveal("instance:exit0")
    let door = try XCTUnwrap(q.ruleSelection)
    var fields = door.fields
    fields.need = 1
    try q.apply(q.interactionChange(door, fields: fields.json()))
    XCTAssertEqual(q.actor?.overrides?.need, 1)
    XCTAssertNil(q.actor?.overrides?.text)
    let rev = q.revision
    let old = q.files
    q.startPlacement("guard")
    q.activateCell(9 * 20 + 16)
    XCTAssertEqual(q.revision, rev)
    XCTAssertEqual(q.files, old)
    try Data("external".utf8).write(to: root.appendingPathComponent(rulesFile))
    XCTAssertThrowsError(try q.save())
    XCTAssertEqual(q.files, old)
  }
  @MainActor func testNavigatorDoesNotChangeBuild() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer {
      try? FileManager.default.removeItem(at: root)
      UserDefaults.standard.removeObject(forKey: LibraryNavigation.key(root))
    }
    let p = try objectFixture(root)
    let digest = try BuildInputs(root).digest
    let initial = p.files
    let ids = [
      "room:1", "object:guard", "sprite:cell", "handler:src/rules.rs:rules::interaction", "flag:0",
    ]
    let all = Set(LibraryIndex.groups)
    for (group, id) in zip(LibraryIndex.groups, ids) {
      p.nav.closed = all
      p.nav.search = try XCTUnwrap(p.index.entries[id]).name
      XCTAssertTrue(p.index.rows(group, p.nav).contains { $0.0.id == id })
      p.nav.search = ""
      XCTAssertTrue(p.index.rows(group, p.nav).isEmpty)
      p.reveal(id)
      XCTAssertEqual(p.nav.closed, all.subtracting([group]))
      XCTAssertTrue(p.index.rows(group, p.nav).contains { $0.0.id == id })
      let a = "parent" + group
      let b = "child" + group
      try p.organize("Folders") {
        $0.folders.append(LibraryFolder(id: a, section: group, name: "Parent", parent: ""))
        $0.folders.append(LibraryFolder(id: b, section: group, name: "Nested", parent: a))
      }
      try p.fileEntries([id], group: group, parent: b)
      XCTAssertThrowsError(try p.fileEntries(["folder:" + a], group: group, parent: b))
      XCTAssertThrowsError(
        try p.fileEntries([id], group: group == "Code" ? "Rooms" : "Code", parent: ""))
      try p.organize("Remove") { try $0.remove(a) }
      XCTAssertTrue((p.index.paths[id] ?? "").contains("Nested"))
      p.undo()
      XCTAssertTrue((p.index.paths[id] ?? "").contains("Parent"))
      p.undo(true)
      XCTAssertEqual(p.nav.selected, id)
    }
    XCTAssertEqual(p.index.entries.values.filter { $0.kind == "flag" }.count, 8)
    for id in ["sheet:station", "sprite:walk", "object:player", "object:guard", "room:1"] {
      XCTAssertNotNil(p.index.deletionBlocks[id])
    }
    p.nav.closed = all
    p.nav.search = "Sentry"
    XCTAssertFalse(p.index.rows("Objects", p.nav).isEmpty)
    p.nav.disclose("Objects")
    XCTAssertTrue(p.index.rows("Objects", p.nav).isEmpty)
    p.nav.disclose("Objects")
    p.nav.search = ""
    XCTAssertEqual(p.nav.closed, all)
    XCTAssertTrue(p.index.rows("Objects", p.nav).isEmpty)
    let path = p.index.paths["sprite:cell"]
    try p.fileEntries(["sheet:station"], group: "Sprites", parent: "")
    XCTAssertEqual(p.index.paths["sprite:cell"], path)
    XCTAssertEqual(p.index.entries["sprite:walk"]?.parent, "sheet:station")
    try p.fileEntries(["sprite:cell"], group: "Sprites", parent: nil)
    XCTAssertEqual(p.index.entries["sprite:cell"]?.parent, "sheet:station")
    try p.organize("Layout") {
      $0.positions["1"] = [132, 42]
      $0.labels["0"] = "Auxiliary Power"
    }
    p.nav.closed = all
    p.nav.remember(root)
    try p.save()
    let q = try Project(root: root)
    XCTAssertEqual(q.nav.closed, all)
    XCTAssertEqual(q.index.org.positions["1"], [132, 42])
    XCTAssertEqual(q.index.paths, p.index.paths)
    XCTAssertEqual(q.files[worldFile], initial[worldFile])
    XCTAssertEqual(try BuildInputs(root).digest, digest)
    q.nav.search = "Lamp 1"
    XCTAssertTrue(q.index.rows("Variables", q.nav).contains { $0.0.id == "flag:0" })
    XCTAssertFalse(q.dirty)
    XCTAssertTrue(q.undos.isEmpty)
    q.edit(Data((q.text(rulesFile) + "\nfn interaction() {\n}\n").utf8), file: rulesFile)
    XCTAssertNil(q.index.handlers[ids[3]])
    XCTAssertFalse(q.index.warnings.isEmpty)
  }
  @MainActor func testLargeOutlineAndLocalPreferences() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    let game = root.appendingPathComponent("game")
    let other = root.appendingPathComponent("other")
    defer {
      try? FileManager.default.removeItem(at: root)
      for url in [game, other] {
        UserDefaults.standard.removeObject(forKey: LibraryNavigation.key(url))
      }
    }
    let initial = try objectFixture(game)
    let file = try XCTUnwrap(initial.files[worldFile])
    var value = try XCTUnwrap(JSONSerialization.jsonObject(with: file) as? [String: Any])
    var defs = try XCTUnwrap(value["definitions"] as? [[String: Any]])
    var rooms = try XCTUnwrap(value["rooms"] as? [[String: Any]])
    for n in defs.count..<120 {
      var d = defs[1]
      d["name"] = "Sentry \(n)"
      d["id"] = "sentry-\(n)"
      defs.append(d)
    }
    for n in rooms.count..<24 {
      var r = rooms[0]
      r["objects"] = []
      r["id"] = n
      r["name"] = "Room \(n)"
      rooms.append(r)
    }
    value["rooms"] = rooms
    value["next_id"] = rooms.count
    value["definitions"] = defs
    let authored = try JSONSerialization.data(withJSONObject: value)
    XCTAssertLessThan(authored.count, 131072)
    try authored.write(to: game.appendingPathComponent(worldFile))
    let p = try Project(root: game)
    let digest = try BuildInputs(game).digest
    XCTAssertEqual(p.index.counts["Objects"], 120)
    XCTAssertEqual(p.index.counts["Rooms"], 24)
    let group = "Objects"
    let target = "object:sentry-119"
    try p.organize("Nested") {
      $0.folders.append(.init(id: "a", section: group, name: "Machines", parent: ""))
      $0.folders.append(.init(id: "b", section: group, name: "Guards", parent: "a"))
    }
    try p.fileEntries([target, "object:sentry-116"], group: group, parent: "b")
    p.reveal(target)
    let old = p.files
    let history = p.undos.count
    p.nav.disclose(group, false)
    p.nav.disclose(group, true)
    XCTAssertEqual(p.nav.reveal, target)
    XCTAssertEqual(p.nav.selected, target)
    XCTAssertEqual(p.index.entries["folder:a"]?.count, 2)
    XCTAssertTrue(p.nav.expanded.isSuperset(of: ["folder:a", "folder:b"]))
    for key in LibraryIndex.groups { p.nav.disclose(key, false) }
    p.nav.search = "Machines › Guards"
    XCTAssertEqual(p.index.rows(group, p.nav).filter { $0.0.kind == "object" }.count, 2)
    p.nav.search = ""
    XCTAssertTrue(LibraryIndex.groups.allSatisfy { p.index.rows($0, p.nav).isEmpty })
    p.nav.remember(game)
    XCTAssertEqual(p.undos.count, history)
    XCTAssertEqual(p.files, old)
    try p.save()
    XCTAssertEqual(try BuildInputs(game).digest, digest)
    let restored = try Project(root: game)
    XCTAssertEqual(restored.nav.closed, Set(LibraryIndex.groups))
    XCTAssertEqual(restored.nav.scroll[group], target)
    XCTAssertEqual(restored.files[worldFile], authored)
    XCTAssertTrue(try objectFixture(other).nav.closed.isEmpty)
  }
  @MainActor func testFirstFolderSaveAndCorruptSettings() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let p = try objectFixture(root, settings: false)
    XCTAssertFalse(p.dirty)
    XCTAssertFalse(
      FileManager.default.fileExists(atPath: root.appendingPathComponent(settingsFile).path))
    try p.organize("Folder") {
      $0.folders.append(.init(id: "a", section: "Variables", name: "Power", parent: ""))
    }
    try p.save()
    p.undo()
    try p.save()
    XCTAssertTrue(try Project(root: root).index.org.folders.isEmpty)
    let bad = Data(#"{"version":22,"doNotErase":42}"#.utf8)
    try bad.write(to: root.appendingPathComponent(settingsFile))
    let q = try Project(root: root)
    XCTAssertTrue(q.index.protected)
    XCTAssertThrowsError(try q.organize("Move") { $0.labels["1"] = "test" })
    q.updateSettings { $0.actorsLocked = true }
    XCTAssertEqual(q.files[settingsFile], bad)
    XCTAssertFalse(q.dirty)
  }
  @MainActor func testConvertCopiesAndPocketIdentity() async throws {
    guard let path = ProcessInfo.processInfo.environment["STUDIO_TEST_CLI"] else {
      throw XCTSkip("Needs installed RGB.")
    }
    let fm = FileManager.default
    let cli = URL(fileURLWithPath: path)
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? fm.removeItem(at: root) }
    XCTAssertThrowsError(try Tools.requireObjects(URL(fileURLWithPath: "/usr/bin/false")))
    try Tools.requireObjects(cli)
    for name in ["relay", "relay-rules"] {
      let game = root.appendingPathComponent(name)
      let copy = root.appendingPathComponent(name + "-copy")
      _ = try Run.execute(cli, ["new", "--template", name, game.path], showErrors: true)
      _ = try Run.execute(cli, ["build"], directory: game, timeout: 240, showErrors: true)
      let p = try Project(root: game)
      let before = try BuildInputs(game).digest
      XCTAssertTrue(p.canConvert)
      do {
        try await p.convert(to: game)
        XCTFail("Conversion overwrote an existing game.")
      } catch {}
      let nested = game.appendingPathComponent("tests/external.rs")
      try Data("// initial".utf8).write(to: nested)
      do {
        try await p.convert(to: copy) { try Data("// changed".utf8).write(to: nested) }
        XCTFail("Published a mixed copy.")
      } catch { XCTAssertFalse(fm.fileExists(atPath: copy.path)) }
      do {
        try await p.convert(to: copy) { p.runningCommand?.stop() }
        XCTFail("Published after cancellation.")
      } catch { XCTAssertFalse(fm.fileExists(atPath: copy.path)) }
      let wrapper = game.appendingPathComponent("build.rs")
      try Data("compile_error!();".utf8).write(to: wrapper)
      do {
        try await p.convert(to: copy)
        XCTFail("Accepted unknown build controls.")
      } catch { XCTAssertFalse(fm.fileExists(atPath: copy.path)) }
      try fm.removeItem(at: wrapper)
      let manifest = game.appendingPathComponent("Cargo.toml")
      let bytes = try Data(contentsOf: manifest)
      let custom = String(decoding: bytes, as: UTF8.self).replacingOccurrences(
        of: "[package]", with: "[package]\nbuild = \"compile.rs\"")
      try Data(custom.utf8).write(to: manifest)
      do {
        try await p.convert(to: copy)
        XCTFail("Accepted a custom build command.")
      } catch { XCTAssertFalse(fm.fileExists(atPath: copy.path)) }
      try bytes.write(to: manifest)
      try await p.convert(to: copy)
      XCTAssertEqual(
        try Data(contentsOf: copy.appendingPathComponent("tests/external.rs")),
        Data("// changed".utf8))
      XCTAssertTrue(try Project(root: copy).linked)
      _ = try Run.execute(
        cli, ["test", "tests/route.json"], directory: copy, timeout: 240, showErrors: true)
      for key in [
        "assets/tiles.bin", "assets/cells.bin", "assets/objects.bin", "src/game.rs",
        interactionFile, "tests/route.json",
      ] {
        XCTAssertEqual(
          try SourceFile.read(key, in: game).bytes, try SourceFile.read(key, in: copy).bytes)
      }
      try fm.removeItem(at: nested)
      XCTAssertEqual(try BuildInputs(game).digest, before)
    }
    let game = root.appendingPathComponent("linked")
    _ = try Run.execute(cli, ["new", "--template", "objects", game.path], showErrors: true)
    let p = try Project(root: game)
    p.addTestCell()
    try p.save()
    let stage = root.appendingPathComponent("stage")
    let inputs = try BuildInputs(game)
    try inputs.stage(in: stage)
    _ = try Run.execute(
      cli, ["test", "tests/smoke.json"], directory: stage, timeout: 240, showErrors: true)
    let id = UUID()
    let live = PrivateFiles.base.appendingPathComponent("Live/" + id.uuidString)
    defer { try? fm.removeItem(at: live) }
    let rev = try inputs.publish(stage, id: id)
    let receipt = try JSONDecoder().decode(
      BuildMap.Receipt.self, from: SourceFile.read("receipt.json", in: live).bytes)
    let fields: [String: Any] = [
      "room_id": ["type": "u8", "value": 1], "power": ["type": "u8", "value": 1],
      "dialogue": ["type": "u8", "value": 0], "room_lifetime": ["type": "u16", "value": 2],
    ]
    let payload: [String: Any] = [
      "game": ["available": true, "objects": ["game": fields]], "version": 1, "frame": 24,
      "first": 1, "cycle": 2000, "buttons": 0, "session": "a", "run": "b", "engine": "test",
      "rom": receipt.rom, "descriptor": receipt.descriptor,
    ]
    let state = try JSONDecoder().decode(
      Observation.self, from: JSONSerialization.data(withJSONObject: payload))
    let map = try BuildMap(authorized: live, for: state)
    let item = try XCTUnwrap(map.targets.first { $0.instanceID == "local" })
    let packet = Handoff(
      nonce: UUID(), created: Date(),
      capture: Capture(state: state, rgb: Data(repeating: 0, count: 160 * 144 * 3)),
      selection: item.id, revision: rev, symbol: nil, liveID: id)
    p.launches[id] = rev
    try p.focus(packet, map: map)
    XCTAssertEqual(p.selectedUse?.id, "local")
    XCTAssertEqual(p.definition?.id, "test-power")
    p.reveal("object:test-power")
    XCTAssertEqual(p.index.uses["test-power"]?.count, 2)
    try p.apply(p.libraryChange("Remove", "remove", ["id": "local"]))
    try p.save()
    XCTAssertThrowsError(try p.focus(packet, map: map))
  }
}
extension Project {
  @MainActor fileprivate func addTestCell() {
    let item: [String: Any] = [
      "id": "test-power", "name": "Power Cell", "kind": "pickup", "sprite": "cell",
      "defaults": ["need": 0, "give": 1, "text": "CELL FOUND", "locked": ""] as [String: Any],
    ]
    performLibrary("Add", "create", ["item": item], file: ("object:test-power", "f3"))
    for i in 0...1 {
      let actor: [String: Any] = [
        "id": i == 0 ? "dock" : "local", "definition": "test-power", "x": 6, "y": 9,
        "overrides": i == 1 ? ["text": "BACKUP CELL"] : [:],
      ]
      performLibrary("Place", "place", ["roomID": i, "item": actor])
    }
  }
}

extension StudioTests {
  private var designExample: String {
    """
    ---
    rgb:
      name: windmail
      template: blank
      target: dmg
    ---
    # Windmail
    Land on the postbox. Example text such as "target: cgb" cannot change settings.
    """
  }

  func testDesignHeader() throws {
    let base = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let guide = try String(
      contentsOf: base.appendingPathComponent(
        "skills/rgb-game-design/references/handoff.md"), encoding: .utf8)
    let sample = try XCTUnwrap(guide.components(separatedBy: "```yaml\n").dropFirst().first)
      .components(separatedBy: "\n```")[0]
    let expected = GameSettings(name: "windmail", template: .blank, target: .dmg)
    XCTAssertEqual(try GameSettings.read(sample + "\n# A puzzle"), expected)
    XCTAssertEqual(
      try GameSettings.read(
        "\u{feff}"
          + designExample.replacingOccurrences(
            of: "\n", with: "\r\n")), expected)
    for starter in GameStarter.allCases {
      let spec = designExample.replacingOccurrences(
        of: "template: blank", with: "template: \(starter.rawValue)")
      XCTAssertEqual(try GameSettings.read(spec)?.template, starter)
    }
    XCTAssertNil(try GameSettings.read("# Older game\n" + designExample))
    XCTAssertNil(try GameSettings.read("---\ntitle: Example\n---\n" + designExample))
    XCTAssertThrowsError(try GameSettings.read("---\ntitle: Example\nrgb: {}\n---\n# Game"))
    for (original, replacement) in [
      ("windmail", "../other"), ("windmail", "rgb-game"), ("windmail", "-a"),
      ("windmail", String(repeating: "x", count: 65)), ("windmail", "a b"),
      ("windmail", "a;echo"), ("  target: dmg", "  name: shadow"),
      ("blank", "unknown"), ("dmg", "color"), ("  name:", "name:"),
      ("  target: dmg", "  script: run"), ("  target: dmg", ""),
      ("rgb:", "rgb:\n  name: extra"), ("---\n#", "#"),
    ] {
      XCTAssertThrowsError(
        try GameSettings.read(
          designExample.replacingOccurrences(
            of: original, with: replacement)), replacement)
    }
    XCTAssertThrowsError(try GameSettings.read(sample + "\n\n"))
  }

  func testDesignSourceBoundaries() throws {
    let fm = FileManager.default
    let dir = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? fm.removeItem(at: dir) }
    let url = dir.appendingPathComponent("SPEC.md")
    let sibling = dir.appendingPathComponent("INTENT.md")
    try Data(designExample.utf8).write(to: sibling)
    XCTAssertThrowsError(try GameDesign(url: sibling))
    try fm.createSymbolicLink(at: url, withDestinationURL: sibling)
    XCTAssertThrowsError(try GameDesign(url: url))
    try fm.removeItem(at: url)
    for bad in [Data([0xff]), Data(), Data(count: 1_048_577)] {
      try bad.write(to: url)
      XCTAssertThrowsError(try GameDesign(url: url))
    }
    try fm.removeItem(at: sibling)
    try fm.createSymbolicLink(at: sibling, withDestinationURL: url)
    try Data("# Legacy game".utf8).write(to: url)
    let legacy = try GameDesign(url: url)
    XCTAssertNil(legacy.recommendation)
    XCTAssertNil(legacy.intent)
  }

  func testDesignCreationFailuresPreserveExistingFiles() throws {
    let dir = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    let fm = FileManager.default
    defer { try? fm.removeItem(at: dir) }
    let spec = dir.appendingPathComponent("SPEC.md")
    let game = dir.appendingPathComponent("windmail")
    try Data(designExample.utf8).write(to: spec)
    let design = try GameDesign(url: spec)
    let settings = try XCTUnwrap(design.recommendation)
    func create(command: CommandHandle = CommandHandle(), _ generate: (URL) throws -> Void) throws {
      _ = try design.create(in: dir, settings: settings, includeIntent: false, command: command) {
        args in
        let root = URL(fileURLWithPath: try XCTUnwrap(args.last))
        try fm.createDirectory(
          at: root.appendingPathComponent("src"), withIntermediateDirectories: true)
        for (file, content) in [
          ".rgb-project": "rgb-starter-v2\n", "src/game.rs": "// game",
          "rgb.toml": "target = \"dmg\"\n", "header.toml": "cgb_flag = \"None\"\n",
        ] {
          try Data(content.utf8).write(to: root.appendingPathComponent(file))
        }
        try generate(root)
      }
    }
    XCTAssertThrowsError(try create { _ in throw StudioError("Generator stopped") })
    let handle = CommandHandle()
    XCTAssertThrowsError(try create(command: handle) { _ in handle.stop() })
    XCTAssertFalse(fm.fileExists(atPath: game.path))
    XCTAssertThrowsError(
      try create { stage in
        try Data("unexpected".utf8).write(to: stage.appendingPathComponent("SPEC.md"))
      })
    XCTAssertThrowsError(
      try create { _ in
        try fm.createDirectory(at: game, withIntermediateDirectories: false)
      })
    XCTAssertEqual(try fm.contentsOfDirectory(atPath: game.path), [])
    XCTAssertThrowsError(try create { _ in XCTFail("Destination is already occupied") })
    try fm.removeItem(at: game)
    let revised = Data("# Changed externally".utf8)
    XCTAssertThrowsError(try create { _ in try revised.write(to: spec) })
    XCTAssertEqual(try Data(contentsOf: spec), revised)
    XCTAssertEqual(try fm.contentsOfDirectory(atPath: dir.path), ["SPEC.md"])
  }

  @MainActor func testDesignProgressGuardsNewCommands() {
    let app = StudioApp()
    let panel = NSPanel()
    app.designProgress = panel
    defer { panel.orderOut(nil) }
    app.newGameFromDesign()
    XCTAssertTrue(panel.isVisible)
    panel.orderOut(nil)
    app.createGame()
    XCTAssertTrue(panel.isVisible)
    XCTAssertEqual(app.applicationShouldTerminate(NSApp), .terminateCancel)
  }

  func testDesignCodexDestination() throws {
    let dir = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    let fm = FileManager.default
    defer { try? fm.removeItem(at: dir) }
    XCTAssertThrowsError(try CodexDesktop.resolve(in: [dir]))
    let contents = dir.appendingPathComponent("Codex.app/Contents")
    try fm.createDirectory(at: contents, withIntermediateDirectories: true)
    let plist = try PropertyListSerialization.data(
      fromPropertyList: [
        "CFBundleIdentifier": "com.openai.codex", "CFBundlePackageType": "APPL",
      ], format: .xml, options: 0)
    try plist.write(to: contents.appendingPathComponent("Info.plist"))
    XCTAssertThrowsError(try CodexDesktop.resolve(in: [dir]))
    if let path = ProcessInfo.processInfo.environment["STUDIO_TEST_CODEX_APP"] {
      let app = URL(fileURLWithPath: path)
      try fm.createSymbolicLink(
        at: dir.appendingPathComponent("ChatGPT.app"), withDestinationURL: app)
      XCTAssertThrowsError(try CodexDesktop.resolve(in: [dir]))
      let match = try CodexDesktop.resolve(in: [dir, app.deletingLastPathComponent()])
      XCTAssertEqual(match.path, app.path)
    }
  }

  @MainActor func testDesignImportWithNativeGenerator() throws {
    guard let path = ProcessInfo.processInfo.environment["STUDIO_TEST_CLI"] else {
      throw XCTSkip("Requires a native RGB CLI.")
    }
    let cli = URL(fileURLWithPath: path)
    let fm = FileManager.default
    let parent = try PrivateFiles.folder("StudioTests/" + UUID().uuidString + "/A designer's games")
    defer { try? fm.removeItem(at: parent.deletingLastPathComponent()) }
    let spec = parent.appendingPathComponent("SPEC.md")
    let intent = parent.appendingPathComponent("INTENT.md")
    let original = Data(designExample.utf8)
    try original.write(to: spec)
    try Data("A paper plane".utf8).write(to: intent)
    let design = try GameDesign(url: spec)
    for (i, template) in GameStarter.allCases.enumerated() {
      let target = GameTarget.allCases[i % GameTarget.allCases.count]
      let settings = GameSettings(name: "flight_\(i)", template: template, target: target)
      let game = try design.create(in: parent, settings: settings, includeIntent: i != 0) { args in
        _ = try Run.execute(cli, args, showErrors: true)
      }
      XCTAssertEqual(game.lastPathComponent, settings.name)
      let p = try Project(root: game)
      XCTAssertEqual(try p.codexFolder(), game)
      XCTAssertFalse(p.trusted)
      XCTAssertEqual(try SourceFile.read("SPEC.md", in: game).bytes, original)
      if i == 0 {
        XCTAssertFalse(fm.fileExists(atPath: game.appendingPathComponent("INTENT.md").path))
      } else {
        XCTAssertEqual(try SourceFile.read("INTENT.md", in: game).bytes, Data("A paper plane".utf8))
      }
      let inputs = try BuildInputs(game)
      XCTAssertNil(inputs.files["SPEC.md"])
      XCTAssertNil(inputs.files["INTENT.md"])
      let config = String(decoding: try XCTUnwrap(inputs.files["rgb.toml"]), as: UTF8.self)
      XCTAssertTrue(config.contains("name = \"\(settings.name)\""))
      XCTAssertTrue(config.contains("target = \"\(target.rawValue)\""))
      XCTAssertTrue(
        String(decoding: try XCTUnwrap(inputs.files["header.toml"]), as: UTF8.self)
          .contains("cgb_flag = \"\(target.flag)\""))
      XCTAssertEqual(p.hasRules, template == .relayRules || template == .objects)
      XCTAssertEqual(p.linked, template == .objects)
      if template == .relayRules {
        let stage = parent.appendingPathComponent("staged")
        try inputs.stage(in: stage)
        _ = try Run.execute(cli, ["build"], directory: stage, timeout: 600, showErrors: true)
        XCTAssertEqual(try BuildInputs(stage).digest, inputs.digest)
        XCTAssertTrue(
          fm.fileExists(atPath: stage.appendingPathComponent("target/cartridge/flight_2.gbc").path))
      }
      p.edit(Data("// unsaved".utf8), file: p.source)
      XCTAssertThrowsError(try p.codexFolder())
    }
    XCTAssertEqual(try Data(contentsOf: spec), original)
  }
}

extension StudioTests {
  @MainActor func testSingleSprites() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer {
      try? FileManager.default.removeItem(at: root)
      UserDefaults.standard.removeObject(forKey: LibraryNavigation.key(root))
    }
    let p = try objectFixture(root)
    let original = p.files
    let parent = try XCTUnwrap(p.index.org.folders.first { $0.section == "Sprites" }).id
    for (w, h) in [(0, 8), (9, 16), (8, 7), (56, 48), (Int.max, Int.max)] {
      XCTAssertThrowsError(try p.newPicture("Test", w, h, parent))
    }
    XCTAssertThrowsError(try p.newPicture(" ", 8, 8, parent))
    XCTAssertEqual(original, p.files)
    try p.newPicture("Bird", 24, 16, parent)
    let id = p.nav.selected
    XCTAssertEqual(p.selection?.parent, "folder:" + parent)
    XCTAssertEqual(p.artWidth, 24)
    XCTAssertEqual(p.artHeight, 16)
    XCTAssertEqual(try p.pixels(p.tile), [Int](repeating: 0, count: 384))
    XCTAssertThrowsError(try p.newPicture("BIRD", 8, 8, ""))
    p.undo()
    XCTAssertFalse(p.dirty)
    XCTAssertNil(p.index.entries[id])
    p.undo(true)
    p.reveal(id)
    XCTAssertThrowsError(try p.artChange(tile: p.tile, points: [[384, 2]]))
    try p.apply(p.artChange(tile: p.tile, points: [[0, 1], [383, 3], [24 * 8 + 8, 2]]))
    let image = try XCTUnwrap(p.picture)
    let grid = image.sheet()
    XCTAssertEqual(grid.columns, 3)
    XCTAssertEqual(grid.rows, 2)
    XCTAssertEqual(grid.cells[0].first, "1")
    XCTAssertEqual(grid.cells[4].first, "2")
    XCTAssertEqual(grid.cells[5].last, "3")
    let png = try XCTUnwrap(NSBitmapImageRep(data: p.exportFrame()))
    XCTAssertEqual([png.pixelsWide, png.pixelsHigh], [24, 16])
    let draft = try p.artChange(tile: p.tile, points: [[1, 3]])
    p.choose("folder:" + parent)
    XCTAssertThrowsError(try p.apply(draft))
    p.reveal(id)
    try p.newPicture("Bird 2", 24, 16, "", copying: image)
    XCTAssertNotEqual(id, p.nav.selected)
    XCTAssertEqual(try p.pixels(0), image.shades)
    try p.apply(p.artChange(tile: 0, points: [[0, 0]]))
    let copy = try XCTUnwrap(p.selection)
    try p.modifyPicture(copy, "Bird copy")
    XCTAssertEqual(p.picture?.name, "Bird copy")
    try p.modifyPicture(copy, nil)
    try p.apply(XCTUnwrap(p.pending))
    XCTAssertNil(p.index.entries[copy.id])
    p.undo()
    XCTAssertEqual(p.index.pictures[copy.id]?.pixels.first, "0")
    p.reveal(id)
    XCTAssertEqual(p.picture?.pixels.first, "1")
    try p.save()
    XCTAssertFalse(p.dirty)
    XCTAssertEqual(try BuildInputs(root).files[spriteSource], p.files[spriteSource])
    let reopened = try Project(root: root)
    XCTAssertEqual(reopened.picture?.pixels, image.pixels)
    XCTAssertEqual(reopened.index.pictures.count, 2)
    XCTAssertEqual(reopened.selection?.parent, "folder:" + parent)
    XCTAssertEqual(reopened.files[worldFile], original[worldFile])
    try Data(#"{"version":1,"sprites":[{}]}"#.utf8).write(
      to: root.appendingPathComponent(spriteSource))
    XCTAssertThrowsError(try Project(root: root))
  }

  @MainActor func testSizedRooms() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer {
      try? FileManager.default.removeItem(at: root)
      UserDefaults.standard.removeObject(forKey: LibraryNavigation.key(root))
    }
    let p = try objectFixture(root)
    let original = p.files
    let folder = try XCTUnwrap(p.index.org.folders.first { $0.section == "Rooms" }).id
    XCTAssertThrowsError(try p.newRoom("Narrow", 2, 12, ""))
    XCTAssertThrowsError(try p.newRoom("Wide", 33, 18, ""))
    XCTAssertEqual(original, p.files)
    try p.newRoom("Garden", 12, 7, folder)
    let room = try XCTUnwrap(p.level)
    let key = try XCTUnwrap(room.id)
    let bounds = RoomSize(width: 12, height: 7)
    XCTAssertEqual(p.selection?.parent, "folder:" + folder)
    XCTAssertEqual(p.roomSize(room), bounds)
    let sentry = try XCTUnwrap(p.world?.definitions?.first { $0.kind == "enemy" })
    let starts = Set(p.index.guides[p.room].availableStarts.map { Int($0.y) * 20 + Int($0.x) })
    for cell in 0..<360 {
      XCTAssertEqual(starts.contains(cell), p.placementIssue(cell, sentry) == nil)
    }
    XCTAssertEqual(room.spawn, [2, 5])
    XCTAssertEqual(p.cellDescription(6 * 20 + 11), "Wall")
    XCTAssertEqual(p.cellDescription(6 * 20 + 12), "Outside room")
    XCTAssertEqual(p.cellDescription(7 * 20 + 1), "Outside room")
    XCTAssertEqual(LinkedRoom(p: p).pos(CGPoint(x: 119, y: 69), 10), 131)
    XCTAssertNil(LinkedRoom(p: p).pos(CGPoint(x: 120, y: 69), 10))
    XCTAssertNil(LinkedRoom(p: p).pos(CGPoint(x: 119, y: 70), 10))
    let before = p.files
    p.stroke([[110, 1], [111, 0]])
    XCTAssertEqual(p.files, before)
    p.stroke([[110, 1]])
    XCTAssertEqual(p.cellDescription(110), "Wall")
    p.undo()
    XCTAssertEqual(before, p.files)
    p.undo()
    XCTAssertEqual(original, p.files)
    p.undo(true)
    p.reveal("room:\(key)")
    let next = try XCTUnwrap(p.world?.nextID)
    try p.apply(
      p.libraryChange(
        "Copy", "room", ["copy": key, "name": "Copy", "id": "clone"], file: ("room:\(next)", "")))
    p.reveal("room:\(next)")
    XCTAssertEqual(p.roomSize(try XCTUnwrap(p.level)), bounds)
    p.modifyEntry(try XCTUnwrap(p.selection), name: nil)
    try p.apply(XCTUnwrap(p.pending))
    XCTAssertNil(p.index.org.roomSizes?[String(next)])
    try p.newRoom("Small", 3, 3, "")
    XCTAssertEqual(p.level?.spawn, [1, 1])
    try p.newRoom("Hall", 20, 18, "")
    XCTAssertEqual(p.roomSize(try XCTUnwrap(p.level)), RoomSize())
    XCTAssertEqual(p.level?.spawn, [2, 9])
    p.reveal("room:\(key)")
    try p.save()
    XCTAssertFalse(
      FileManager.default.fileExists(atPath: root.appendingPathComponent(spriteSource).path))
    let reopened = try Project(root: root)
    XCTAssertEqual(reopened.roomSize(try XCTUnwrap(reopened.level)), bounds)
    XCTAssertEqual(reopened.selection?.parent, "folder:" + folder)
    XCTAssertEqual(reopened.index.org.roomSizes?.count, 2)
    XCTAssertFalse(reopened.dirty)
  }
}

extension StudioTests {
  @MainActor func testScrollingRooms() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer {
      try? FileManager.default.removeItem(at: root)
      UserDefaults.standard.removeObject(
        forKey: LibraryNavigation.key(root.appendingPathComponent("field")))
    }
    let game = root.appendingPathComponent("field")
    let cli = ProcessInfo.processInfo.environment["STUDIO_TEST_CLI"].map {
      URL(fileURLWithPath: $0)
    }
    if let cli {
      _ = try Run.execute(cli, ["new", "--template", "objects", game.path], showErrors: true)
      XCTAssertEqual(try Project(root: game).scrollingSupport, .ready)
    } else {
      let incomplete = try objectFixture(game)
      XCTAssertThrowsError(try incomplete.newRoom("Field", 32, 32, ""))
      XCTAssertFalse(incomplete.dirty)
    }
    // Original MIT starter, compiler and display library from ab18da7.
    let old = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent(
      "Fixtures")
    for (file, fixture) in [
      (ScrollingSupport.compiler, "compiler"), (ScrollingSupport.game, "game"),
      (ScrollingSupport.sdk, "display"),
    ] {
      let dest = game.appendingPathComponent(file)
      try FileManager.default.createDirectory(
        at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
      let source = try SourceFile.read("objects-" + fixture + ".txt", in: old).bytes
      try source.write(to: dest)
    }
    let p = try Project(root: game)
    let initial = p.files
    XCTAssertEqual(p.scrollingSupport, .upgrade)
    try p.newRoom("Field", 32, 32, "")
    XCTAssertEqual(p.scrollingSupport, .ready)
    XCTAssertEqual(p.level?.columns, 32)
    XCTAssertEqual(p.level?.rows.count, 32)
    XCTAssertEqual(p.cell, 9 * 32 + 2)
    p.undo()
    XCTAssertEqual(p.files, initial)
    p.undo(true)
    p.reveal("room:2")
    let grid = LinkedRoom(p: p)
    XCTAssertEqual(grid.pos(CGPoint(x: 305, y: 305), 10), 990)
    p.stroke([[990, 1]])
    XCTAssertEqual(p.cellDescription(990), "Wall")
    p.undo()
    XCTAssertEqual(p.cellDescription(990), "Floor")
    p.activateCell(990, drop: "door")
    XCTAssertEqual(p.selectedUse?.actor.x, 30, p.status)
    XCTAssertEqual(p.selectedUse?.actor.y, 30)
    XCTAssertEqual(p.cell, 990)
    p.activateCell(28 * 32 + 28, drop: "guard")
    XCTAssertEqual(p.selectedUse?.actor.kind, "enemy", p.status)
    try p.apply(p.move(26, room: p.room, slot: p.slot))
    XCTAssertEqual(p.cell, 28 * 32 + 26)
    XCTAssertThrowsError(try p.move(29, room: p.room, slot: p.slot))
    try p.newRoom("Tower", 10, 28, "")
    XCTAssertEqual(p.roomSize(try XCTUnwrap(p.level)), RoomSize(width: 10, height: 28))
    XCTAssertEqual(p.level?.columns, 20)
    XCTAssertEqual(grid.pos(CGPoint(x: 95, y: 275), 10), 549)
    try p.newRoom("Bridge", 30, 6, "")
    XCTAssertEqual(grid.pos(CGPoint(x: 295, y: 55), 10), 179)
    p.reveal("room:2")
    try p.save()
    if let cli {
      _ = try Run.execute(cli, ["build"], directory: game, timeout: 240, showErrors: true)
    }
    let read = try Project(root: game)
    XCTAssertEqual(read.scrollingSupport, .ready)
    XCTAssertEqual(read.level?.mapSize, RoomSize(width: 32, height: 32))
    XCTAssertEqual(read.level?.objects?.last?.x, 26)
    XCTAssertFalse(read.rust.contains(ScrollingSupport.compiler))
    XCTAssertFalse(read.rust.contains(ScrollingSupport.sdk))
    XCTAssertFalse(read.dirty)
    try Data("// custom camera\n".utf8).write(
      to: game.appendingPathComponent(ScrollingSupport.game))
    let custom = try Project(root: game)
    XCTAssertThrowsError(try custom.newRoom("Annex", 23, 20, ""))
    XCTAssertFalse(custom.dirty)
  }

  @MainActor func testCreationLayout() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let p = try objectFixture(root)
    func render(_ name: String, _ content: some View, _ size: CGSize) throws {
      let window = NSWindow(
        contentRect: NSRect(origin: .zero, size: size), styleMask: [.titled], backing: .buffered,
        defer: false)
      window.isReleasedWhenClosed = false
      // The sheet focuses a text field on appearance. Give AppKit a key window
      // and finish editing before detaching each host from the shared project.
      defer {
        window.makeFirstResponder(nil)
        window.contentView = nil
        window.close()
      }
      let view = NSHostingView(
        rootView: content.padding(6).background(Color(nsColor: .windowBackgroundColor)))
      window.contentView = view
      window.center()
      window.makeKeyAndOrderFront(nil)
      view.layoutSubtreeIfNeeded()
      RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.18))
      XCTAssertLessThanOrEqual(view.fittingSize.width, size.width, name)
      if let folder = ProcessInfo.processInfo.environment["STUDIO_UI_EVIDENCE"] {
        let rep = try XCTUnwrap(view.bitmapImageRepForCachingDisplay(in: view.bounds))
        view.cacheDisplay(in: view.bounds, to: rep)
        let url = URL(fileURLWithPath: folder).appendingPathComponent(name + ".png")
        try rep.representation(using: .png, properties: [:])?.write(
          to: url, options: .withoutOverwriting)
      }
    }
    for room in [true, false] {
      try render(
        room ? "new-room" : "new-sprite", NewAsset(p: p, request: .init(room: room, parent: "")),
        .init(width: 420, height: 340))
    }
    try render(
      "new-game-sprite", NewAsset(p: p, request: .init(room: false, parent: "", gameSprite: true)),
      .init(width: 440, height: 460))
    XCTAssertFalse(p.dirty)
    try p.newPicture("Bird", 24, 16, "")
    try render("single", Workspace(project: p), .init(width: 1160, height: 740))
    try p.newRoom("Garden", 12, 10, "")
    try render("small", Workspace(project: p), .init(width: 1160, height: 740))
  }
}

extension StudioTests {
  @MainActor func testObjectRoomGuides() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer {
      try? FileManager.default.removeItem(at: root)
      UserDefaults.standard.removeObject(forKey: LibraryNavigation.key(root))
    }
    let p = try objectFixture(root)
    let initial = p.files
    p.reveal("room:1")
    let guides = p.index.guides[p.room]
    XCTAssertEqual(guides.mobs.count, 1)
    XCTAssertEqual(guides.portals.count, 1)
    let door = try XCTUnwrap(guides.portals.first)
    XCTAssertEqual(door.name, "Dock")
    XCTAssertEqual(door.instance, "exit1")
    XCTAssertEqual(door.arrival, [2, 9])
    let guardObject = try XCTUnwrap(p.world?.definitions?.first { $0.kind == "enemy" })
    let starts = Set(guides.availableStarts.map { Int($0.y) * 20 + Int($0.x) })
    for i in 0..<360 {
      let detail = guides.detail(at: i, stride: 20, mobs: true, portals: true)
      XCTAssertEqual(detail.contains("Sentry"), (227...229).contains(i))
      XCTAssertEqual(detail.contains("Portal → Dock"), i == 197)
      XCTAssertTrue(guides.detail(at: i, stride: 20, mobs: false, portals: false).isEmpty)
      XCTAssertEqual(starts.contains(i), p.placementIssue(i, guardObject) == nil, "Tile \(i)")
    }
    XCTAssertEqual(p.files, initial)
    p.startPlacement(guardObject.id)
    p.activateCell(try XCTUnwrap(starts.min()))
    XCTAssertEqual(p.index.guides[1].mobs.count, 2)
    p.undo()
    XCTAssertEqual(p.index.guides[1].mobs.count, 1)
    try p.apply(p.libraryChange("Remove", "remove", ["id": "exit1"]))
    XCTAssertTrue(p.index.guides[1].portals.isEmpty)
    p.undo()
    XCTAssertEqual(p.index.guides[1].portals.first?.name, "Dock")
    XCTAssertEqual(p.files, initial)
  }

  @MainActor func testScriptedGuidesStaySeparateFromGameData() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let game = try objectFixture(root)
    let url = root.appendingPathComponent(GuideFile.path)
    let bytes = try XCTUnwrap(game.files["src/game.rs"])
    let json = """
      {"version":1,"sources":{"src/game.rs":"\(bytes.fingerprint)"},
       "mobs":[{"room":0,"name":"Dog","areas":[[24,20,9,4],[24,24,8,8]]}],
       "portals":[{"room":0,"destination":1,"rect":[47,41,2,1],"arrival":[4,5],"action":"Walk north"}]}
      """
    try Data(json.utf8).write(to: url)
    let p = try Project(root: root)
    XCTAssertTrue(p.index.warnings.isEmpty)
    let room = p.index.guides[0]
    XCTAssertEqual(room.portals.count, 2)
    XCTAssertEqual(room.portals.last?.arrival, [4, 5])
    XCTAssertEqual(room.mobs.count, 1)
    for i in 0..<360 {
      let text = room.detail(at: i, stride: 20, mobs: true, portals: false)
      XCTAssertEqual(!text.isEmpty, [43, 44, 63].contains(i))
      let exits = room.detail(at: i, stride: 20, mobs: false, portals: true)
      XCTAssertEqual(exits.contains("Walk north"), [105, 106].contains(i))
    }
    XCTAssertEqual(p.files, game.files)
    XCTAssertFalse(p.dirty)
    XCTAssertEqual(p.cellDescription(105), game.cellDescription(105))
    try p.apply(p.change("Edit source", ["src/game.rs": bytes + Data([10])]))
    XCTAssertTrue(p.index.guides[0].mobs.isEmpty)
    XCTAssertEqual(p.index.guides[0].portals.count, 1)
    XCTAssertTrue(p.index.warnings.contains { $0.contains("Source changed") })
    p.undo()
    XCTAssertEqual(p.index.guides[0].mobs.count, 1)
    XCTAssertEqual(p.index.guides[0].portals.count, 2)
    XCTAssertTrue(p.index.warnings.isEmpty)
    XCTAssertFalse(p.dirty)
    for invalid in [
      json.replacingOccurrences(of: "[4,5]", with: "[20,5]"),
      json.replacingOccurrences(of: "47,41,2", with: "47,41,\(Int.max)"),
      json.replacingOccurrences(of: bytes.fingerprint, with: "stale"),
      json.replacingOccurrences(of: "\"destination\":1", with: "\"destination\":100"),
      "{", String(repeating: " ", count: 65537),
    ] {
      try Data(invalid.utf8).write(to: url)
      let reopened = try Project(root: root)
      XCTAssertEqual(reopened.files, game.files)
      XCTAssertTrue(reopened.index.warnings.contains { $0.contains(GuideFile.path) })
      XCTAssertEqual(reopened.index.guides[0].portals.count, 1)
      XCTAssertTrue(reopened.index.guides[0].mobs.isEmpty)
    }
  }
}

extension StudioTests {
  @MainActor func testColorEditorAndTransparency() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let plain = try objectFixture(root)
    XCTAssertNil(plain.index.colors)
    XCTAssertEqual(plain.ink(32).colors, SpriteImage.palette)
    XCTAssertFalse(try XCTUnwrap(plain.tileImage(32)).ink.sprite)

    let poses = #"[{"name":"Run","tiles":[32,33,44,45]}]"#
    try Data(poses.utf8).write(to: root.appendingPathComponent(posesFile))
    let profile = """
      {"version":1,"rooms":{"0":{"base":1,"rows":{"2":5}},"1":{"base":3}},
       "objects":{"32":0,"33":0,"44":0,"45":0,"36":1}}
      """
    let path = root.appendingPathComponent(GameColors.path)
    let bank = root.appendingPathComponent("assets/colors.bin")
    try Data(profile.utf8).write(to: path)
    var bytes = Data(repeating: 0, count: 128)
    // Each pair is one little-endian RGB555 word. Red, green and blue use separate bits.
    bytes.replaceSubrange(64..<72, with: [0, 0, 0x7f, 0x03, 0x1f, 0, 0, 0x7c])
    bytes[74] = 0xe0
    bytes[75] = 3
    bytes[40] = 31
    try bytes.write(to: bank)
    let p = try Project(root: root)
    let view = try XCTUnwrap(p.index.colors)
    XCTAssertEqual(view.bank.count, 16)
    XCTAssertEqual(view.rooms[0]?.rows[1].label, view.bank[1].label)
    XCTAssertEqual(view.rooms[0]?.rows[2].colors, view.bank[5].colors)
    XCTAssertEqual(view.rooms[1]?.rows[2].label, view.bank[3].label)
    let image = try XCTUnwrap(p.tileImage(72))
    XCTAssertTrue(image.ink.sprite)
    XCTAssertEqual(image.ink.colors[1], Color(.sRGB, red: 1, green: 222.0 / 255.0, blue: 0))
    XCTAssertEqual(image.ink.colors[2], Color(.sRGB, red: 1, green: 0, blue: 0))
    XCTAssertEqual(image.ink.colors[3], Color(.sRGB, red: 0, green: 0, blue: 1))
    XCTAssertEqual(p.ink(36).colors[1], Color(.sRGB, red: 0, green: 1, blue: 0))
    XCTAssertFalse(p.ink(1).sprite)
    XCTAssertEqual(image.colors, try p.pixels(72))
    XCTAssertFalse(p.dirty)
    XCTAssertNil(p.files[GameColors.path])
    XCTAssertEqual(p.files[GameColors.file], bytes)
    p.tile = 72
    let shade = (image.colors[0] + 1) % 4
    try p.apply(p.artChange(tile: 72, points: [[0, shade]]))
    XCTAssertEqual(p.tileImage(72)?.colors.first, shade)
    XCTAssertEqual(p.tileImage(72)?.ink.colors, image.ink.colors)
    p.undo()
    XCTAssertEqual(p.tileImage(72)?.colors, image.colors)
    p.undo(true)
    try p.save()
    let reopened = try Project(root: root)
    XCTAssertEqual(try reopened.pixels(72)[0], shade)
    XCTAssertEqual(reopened.ink(72).colors, image.ink.colors)
    XCTAssertEqual(try Data(contentsOf: bank), bytes)
    XCTAssertEqual(try Data(contentsOf: path), Data(profile.utf8))
  }

  @MainActor func testPaletteDetailsAndFallback() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let plain = try objectFixture(root)
    let profile = #"{"version":1,"rooms":{"0":{"base":2}},"objects":{},"detailRooms":[0,1]}"#
    let path = root.appendingPathComponent(GameColors.path)
    let bank = root.appendingPathComponent("assets/colors.bin")
    let layout = root.appendingPathComponent("assets/detail.json")
    try Data(profile.utf8).write(to: path)
    try Data(repeating: 0, count: 128).write(to: bank)
    let row = Array(try XCTUnwrap(plain.world?.rooms[0].rows[9]))
    let brush = try XCTUnwrap(Int(String(row[6]), radix: 32))
    let adjacent = try XCTUnwrap(Int(String(row[7]), radix: 32))
    func decorate(_ pos: Int) throws {
      try JSONSerialization.data(
        withJSONObject: [
          "tiles": Array(0..<72), "details": [[pos, brush, 72], [187, adjacent, 25]],
        ] as [String: Any]
      ).write(to: layout)
    }
    try decorate(186)
    var raw = Data(repeating: 0, count: 73 * 16)
    raw[72 * 16] = 0xa0
    raw[72 * 16 + 1] = 0x60
    try raw.write(to: root.appendingPathComponent("assets/detail.2bpp"))
    let p = try Project(root: root)
    p.choose("room:0")
    XCTAssertEqual(p.index.colors?.rooms[0]?.details[186]?.prefix(4), "1230")
    XCTAssertEqual(p.index.colors?.rooms[0]?.details[187], p.world?.art[25])
    p.stroke([[186, brush == 0 ? 2 : 0]])
    XCTAssertNil(p.index.colors?.rooms[0]?.details[186])
    p.undo()
    XCTAssertEqual(p.index.colors?.rooms[0]?.details[186]?.prefix(4), "1230")
    func checkFallback() throws {
      let opened = try Project(root: root)
      XCTAssertNil(opened.index.colors)
      XCTAssertEqual(opened.ink(32).colors, SpriteImage.palette)
      XCTAssertTrue(opened.index.warnings.contains { $0.contains(GameColors.path) })
      XCTAssertEqual(opened.files, plain.files)
    }
    try decorate(Int.max)
    try checkFallback()
    try decorate(186)
    for invalid in [
      profile.replacingOccurrences(of: "\"base\":2", with: "\"base\":8"),
      profile.replacingOccurrences(of: "[0,1]", with: "[0,0]"), "{",
    ] {
      try Data(invalid.utf8).write(to: path)
      try checkFallback()
    }
    try Data(profile.utf8).write(to: path)
    for size in [0, 127, 129] {
      try Data(repeating: 0, count: size).write(to: bank)
      try checkFallback()
    }
  }
}

extension StudioTests {
  func testBrushContinuityAndFillBoundaries() throws {
    XCTAssertEqual(PixelBrush.line(from: 0, to: 15, width: 16), Array(0...15))
    XCTAssertEqual(
      PixelBrush.line(from: 255, to: 0, width: 16), Array(stride(from: 255, through: 0, by: -17)))
    XCTAssertEqual(PixelBrush.line(from: 9, to: 9, width: 16), [9])
    let cells = [1, 0, 0, 1, 1, 1, 0, 0, 0, 1, 0, 1]
    XCTAssertEqual(PixelBrush.region(0, pixels: cells, width: 4, selection: []), [0, 4, 5, 9])
    XCTAssertEqual(PixelBrush.region(3, pixels: cells, width: 4, selection: []), [3])
    XCTAssertEqual(PixelBrush.region(0, pixels: cells, width: 4, selection: [0, 4, 9]), [0, 4])
    XCTAssertEqual(PixelBrush.region(1, pixels: cells, width: 4, selection: [0, 4]), [])
  }

  @MainActor func testDirectSpriteStroke() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    _ = try objectFixture(root)
    let poses = #"[{"name":"Walk","tiles":[32,33,44,45]},{"name":"Idle","tiles":[32,33,34,35]}]"#
    try Data(poses.utf8).write(to: root.appendingPathComponent(posesFile))
    let p = try Project(root: root)
    p.tile = 72
    XCTAssertThrowsError(try PaletteEdit(p, slot: 1))
    let before = p.files
    let old = try p.pixels(72)
    let points: Set<Int> = [0, 15, 240, 255]
    let shade = try XCTUnwrap((0...3).first { n in points.allSatisfy { old[$0] != n } })
    try p.drawPixels(points, shade: shade)
    XCTAssertNil(p.pending)
    XCTAssertTrue(p.status.contains("Idle"))
    XCTAssertEqual(p.undos.count, 1)
    XCTAssertEqual(try p.pixels(73)[0], shade)
    let painted = try p.pixels(72)
    for i in old.indices { XCTAssertEqual(painted[i], points.contains(i) ? shade : old[i]) }
    try p.drawPixels(points, shade: shade)
    XCTAssertEqual(p.undos.count, 1)
    XCTAssertEqual(try Data(contentsOf: root.appendingPathComponent(worldFile)), before[worldFile])
    p.undo()
    XCTAssertEqual(p.files, before)
    p.undo(true)
    XCTAssertEqual(try p.pixels(72), painted)
    p.selectedPixels = [0]
    try p.drawPixels(points, shade: (shade + 1) % 4)
    XCTAssertEqual(try p.pixels(72)[15], shade)
    XCTAssertEqual(try p.pixels(72)[0], (shade + 1) % 4)
    XCTAssertThrowsError(try p.drawPixels([256], shade: 0))
    XCTAssertThrowsError(try p.drawPixels([0], shade: 4))
    p.pending = try p.artChange(tile: 72, points: [[0, shade]])
    XCTAssertThrowsError(try p.drawPixels([0], shade: shade))
    XCTAssertNotNil(p.pending)
  }

  @MainActor func testPaletteDraftAndSave() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    _ = try objectFixture(root)
    let profile = Data(
      #"{"version":1,"rooms":{"0":{"base":1}},"objects":{"32":2,"33":2,"36":3}}"#.utf8)
    let path = root.appendingPathComponent(GameColors.path)
    try profile.write(to: path)
    let file = root.appendingPathComponent(GameColors.file)
    var bytes = Data(repeating: 0, count: 128)
    bytes[85] = 0x80
    try bytes.write(to: file)
    let p = try Project(root: root)
    let original = p.files
    let inputs = try BuildInputs(root)
    p.tile = 32
    XCTAssertFalse(p.dirty)
    XCTAssertThrowsError(try PaletteEdit(p, slot: 0))
    XCTAssertThrowsError(try PaletteEdit(p, slot: 4))
    XCTAssertNil(PaletteColor(hex: "zzzzzz"))
    XCTAssertNil(PaletteColor(hex: "#123"))
    let pink = try XCTUnwrap(PaletteColor(hex: "#ff0080"))
    XCTAssertEqual(pink.hex, "#FF0084")
    XCTAssertEqual(pink.word, 0x401f)
    for i in 0...31 {
      let c = PaletteColor(UInt16(i | (i << 5) | (i << 10)))
      XCTAssertEqual(PaletteColor(hex: c.hex), c)
    }
    let edit = try PaletteEdit(p, slot: 2)
    try edit.apply(edit.original, to: p)
    XCTAssertFalse(p.dirty)
    p.tile = 33
    XCTAssertThrowsError(try edit.apply(pink, to: p))
    p.tile = 32
    try edit.apply(pink, to: p)
    XCTAssertThrowsError(try edit.apply(pink, to: p))
    XCTAssertNil(p.pending)
    XCTAssertEqual(p.undos.count, 1)
    XCTAssertEqual(p.files[worldFile], original[worldFile])
    XCTAssertEqual(p.tileImage(33)?.ink.colors[2], pink.color)
    XCTAssertNotEqual(p.ink(36).colors[2], pink.color)
    XCTAssertEqual(try Data(contentsOf: file), bytes)
    bytes[84] = 0x1f
    bytes[85] = 0xc0
    XCTAssertEqual(p.files[GameColors.file], bytes)
    p.undo()
    XCTAssertEqual(p.files, original)
    XCTAssertNotEqual(p.ink(32).colors[2], pink.color)
    p.undo(true)
    try p.save()
    let reopened = try Project(root: root)
    XCTAssertEqual(reopened.ink(32).colors[2], pink.color)
    XCTAssertEqual(try BuildInputs(root).files[GameColors.file], bytes)
    XCTAssertNotEqual(try BuildInputs(root).digest, inputs.digest)
    reopened.tile = 0
    let bg = try PaletteEdit(reopened, slot: 0)
    try bg.apply(pink, to: reopened)
    XCTAssertEqual(reopened.index.colors?.bank[bg.bank].colors[0], pink.color)
    try (profile + Data([10])).write(to: path)
    XCTAssertThrowsError(try reopened.save())
    XCTAssertEqual(try Data(contentsOf: file), bytes)
    let conflict = try Project(root: root)
    conflict.tile = 32
    try PaletteEdit(conflict, slot: 1).apply(pink, to: conflict)
    bytes[9] = 1
    try bytes.write(to: file)
    XCTAssertThrowsError(try conflict.save())
    XCTAssertEqual(try Data(contentsOf: file), bytes)
  }
}

extension StudioTests {
  @MainActor private func withSpriteCanvas(
    _ action: @MainActor (Project, NSWindow, NSHostingView<ArtCanvas>) throws -> Void
  ) throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    _ = try objectFixture(root)
    try Data(#"[{"name":"Walk","tiles":[32,33,44,45]}]"#.utf8).write(
      to: root.appendingPathComponent(posesFile))
    try Data(#"{"version":1,"rooms":{},"objects":{"32":0}}"#.utf8).write(
      to: root.appendingPathComponent(GameColors.path))
    try Data(repeating: 0, count: 128).write(to: root.appendingPathComponent(GameColors.file))
    let p = try Project(root: root)
    p.tile = 72
    let window = NSWindow(
      contentRect: NSRect(x: 100, y: 140, width: 505, height: 540), styleMask: [.titled],
      backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    defer { window.close() }
    let host = NSHostingView(rootView: ArtCanvas(project: p))
    window.contentView = host
    window.center()
    window.makeKeyAndOrderFront(nil)
    host.layoutSubtreeIfNeeded()
    settleCanvas()
    try action(p, window, host)
  }

  @MainActor private func settleCanvas() {
    RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.25))
  }

  @MainActor private func click(_ window: NSWindow, _ point: NSPoint) throws {
    func event(_ type: NSEvent.EventType) throws -> NSEvent {
      try XCTUnwrap(
        NSEvent.mouseEvent(
          with: type, location: point, modifierFlags: [],
          timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
          context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
    }
    let down = try event(.leftMouseDown)
    let up = try event(.leftMouseUp)
    NSApp.postEvent(up, atStart: true)
    window.sendEvent(down)
    if let pending = NSApp.nextEvent(
      matching: .leftMouseUp, until: .distantPast, inMode: .default, dequeue: true)
    {
      NSApp.sendEvent(pending)
    }
    settleCanvas()
  }

  @MainActor private func find<T: NSView>(_ type: T.Type, _ view: NSView) -> T? {
    if let hit = view as? T { return hit }
    for child in view.subviews {
      if let hit = find(type, child) { return hit }
    }
    return nil
  }

  @MainActor private func send(
    _ kind: NSEvent.EventType, _ cell: Int, in host: NSHostingView<ArtCanvas>
  ) throws {
    let grid = try XCTUnwrap(find(SpritePointer.Surface.self, host))
    let window = try XCTUnwrap(host.window)
    let point = NSPoint(
      x: (CGFloat(cell % 16) + 0.5) * grid.bounds.width / 16,
      y: (CGFloat(cell / 16) + 0.5) * grid.bounds.height / 16)
    let location = grid.convert(point, to: nil)
    XCTAssertTrue(host.hitTest(host.convert(location, from: nil)) === grid)
    let e = try XCTUnwrap(
      NSEvent.mouseEvent(
        with: kind, location: location, modifierFlags: [],
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
        context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
    switch kind {
    case .leftMouseDown: grid.mouseDown(with: e)
    case .leftMouseDragged: grid.mouseDragged(with: e)
    case .leftMouseUp: grid.mouseUp(with: e)
    default: XCTFail("Unexpected mouse event")
    }
  }
  @MainActor func testCanvasMouseStroke() throws {
    try withSpriteCanvas { p, _, host in
      let initial = try p.pixels(72)
      let cell = try XCTUnwrap(initial.firstIndex { $0 != 3 })
      try send(.leftMouseDown, cell, in: host)
      try send(.leftMouseUp, cell, in: host)
      XCTAssertEqual(try p.pixels(72)[cell], 3)
      XCTAssertNil(p.pending)
      XCTAssertEqual(p.undos.count, 1)
      p.undo()
      let left = cell / 16 * 16
      try send(.leftMouseDown, left, in: host)
      try send(.leftMouseDragged, left + 11, in: host)
      XCTAssertEqual(try p.pixels(72), initial)
      try send(.leftMouseUp, left + 15, in: host)
      XCTAssertEqual(Array(try p.pixels(72)[left...left + 15]), Array(repeating: 3, count: 16))
      XCTAssertEqual(p.undos.count, 1)
      XCTAssertNil(p.pending)
      p.undo()
      XCTAssertEqual(try p.pixels(72), initial)

    }
  }

  @MainActor func testSpriteTools() throws {
    try withSpriteCanvas { p, window, host in
      let picker = try XCTUnwrap(find(NSSegmentedControl.self, host))
      @MainActor func choose(_ tool: SpriteTool) throws {
        picker.selectedSegment = try XCTUnwrap(SpriteTool.allCases.firstIndex(of: tool))
        XCTAssertTrue(picker.sendAction(picker.action, to: picker.target))
        settleCanvas()
      }
      @MainActor func pixel(_ x: Int) throws {
        try send(.leftMouseDown, x, in: host)
        try send(.leftMouseUp, x, in: host)
        settleCanvas()
      }
      let before = try p.pixels(72)
      try choose(.select)
      try pixel(0)
      XCTAssertEqual(p.selectedPixels, [0])
      try choose(.fill)
      try pixel(0)
      XCTAssertEqual(Array(try p.pixels(72).prefix(2)), [3, 0])
      let escape = try XCTUnwrap(
        NSEvent.keyEvent(
          with: .keyDown, location: .zero, modifierFlags: [],
          timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
          context: nil, characters: "\u{1b}", charactersIgnoringModifiers: "\u{1b}",
          isARepeat: false, keyCode: 53))
      NSApp.sendEvent(escape)
      settleCanvas()
      XCTAssertTrue(p.selectedPixels.isEmpty)
      try choose(.sample)
      try pixel(1)
      XCTAssertEqual(picker.selectedSegment, 0)
      XCTAssertEqual(p.undos.count, 1)
      try pixel(0)
      XCTAssertEqual(try p.pixels(72), before)
      XCTAssertNil(p.pending)
    }
  }

  // Click inside the fixed-size editor and picker in logical points. Anchor to the
  // trailing edge of the editor and the top of the popover, independent of display scale.
  @MainActor func testColorPopover() throws {
    try withSpriteCanvas { p, window, host in
      let original = p.files
      @MainActor func preview() throws -> NSWindow {
        let windows = NSApp.windows.filter(\.isVisible)
        try click(window, NSPoint(x: host.bounds.width - 75, y: 51))
        let pop = try XCTUnwrap(
          NSApp.windows.first { $0.isVisible && !windows.contains($0) && $0.frame.height > 320 })
        try click(pop, NSPoint(x: pop.frame.width / 2 + 58, y: pop.frame.height - 145))
        XCTAssertEqual(p.files, original)
        return pop
      }
      let cancel = try preview()
      try click(cancel, NSPoint(x: 62, y: 32))
      XCTAssertFalse(cancel.isVisible)
      XCTAssertEqual(p.files, original)
      XCTAssertTrue(p.undos.isEmpty)
      let apply = try preview()
      try click(apply, NSPoint(x: apply.frame.width - 70, y: 32))
      XCTAssertEqual(p.ink(72).colors[3], try XCTUnwrap(PaletteColor(hex: "#42B5FF")).color)
      XCTAssertEqual(p.undos.count, 1)
      p.undo()
      XCTAssertEqual(p.files, original)
    }
  }
}

extension StudioTests {
  @MainActor func testWideStreet() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let file = root.appendingPathComponent(worldFile)
    _ = try objectFixture(root, settings: false)
    var doc = try XCTUnwrap(
      JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
    var rooms = try XCTUnwrap(doc["rooms"] as? [[String: Any]])
    let wall = String(repeating: "1", count: 80)
    let street = "1" + String(repeating: "0", count: 78) + "1"
    let rows = [wall] + Array(repeating: street, count: 16) + [wall]
    rooms.append(["name": "Street", "spawn": [9, 10], "id": 2, "objects": [], "rows": rows])
    doc["rooms"] = rooms
    doc["next_id"] = 3
    try JSONSerialization.data(withJSONObject: doc).write(to: file)
    let overlays = root.appendingPathComponent(GuideFile.path)
    try FileManager.default.createDirectory(
      at: overlays.deletingLastPathComponent(), withIntermediateDirectories: true)
    let json = """
      {"version":1,"mobs":[{"room":2,"name":"Scout","areas":[[320,64,144,8]]}],
       "portals":[{"room":2,"destination":0,"rect":[574,52,13,1],"arrival":[9,3],"action":"Go north"}]}
      """
    try Data(json.utf8).write(to: overlays)
    XCTAssertThrowsError(try Project(root: root))
    let compiler = root.appendingPathComponent(ScrollingSupport.compiler)
    try FileManager.default.createDirectory(
      at: compiler.deletingLastPathComponent(), withIntermediateDirectories: true)
    try Data("pub fn compile_wide() {}".utf8).write(to: compiler)
    let p = try Project(root: root)
    let guides = p.index.guides[2]
    XCTAssertTrue(
      guides.detail(at: 8 * 80 + 57, stride: 80, mobs: true, portals: true).contains("Scout"))
    XCTAssertTrue(guides.detail(at: 8 * 80 + 58, stride: 80, mobs: true, portals: true).isEmpty)
    let map = WorldCanvas(p: p)
    let portal = try XCTUnwrap(guides.portals.first)
    map.follow(portal, in: try XCTUnwrap(p.world))
    XCTAssertEqual(p.cell, 6 * 80 + 72)
    XCTAssertEqual(p.room, 2)
    XCTAssertEqual(portal.name, "Dock")
    XCTAssertFalse(p.dirty)
    p.choose("room:2", open: true)
    XCTAssertEqual(p.level?.columns, 80)
    p.startPlacement("player")
    XCTAssertEqual(p.nav.tool, .select)
    XCTAssertTrue(p.status.contains("code"))
    XCTAssertThrowsError(try p.libraryChange("Move", "start", ["roomID": 2, "x": 5, "y": 8]))
    XCTAssertThrowsError(try p.newRoom("New Street", 32, 18, ""))
    XCTAssertFalse(p.dirty)
    let view = LinkedRoom(p: p)
    XCTAssertEqual(view.pos(CGPoint(x: 601, y: 91), 10), 780)
    XCTAssertNil(view.pos(CGPoint(x: 800, y: 91), 10))
    let joins = [19, 20, 39, 40, 59, 60, 78]
    p.stroke(joins.map { [9 * 80 + $0, 6] })
    let edited = try XCTUnwrap(p.level?.rows)
    for x in joins { XCTAssertEqual(Array(edited[9])[x], "6") }
    XCTAssertEqual(edited[10], street)
    p.undo()
    XCTAssertEqual(p.level?.rows, rows)
    p.undo(true)
    try p.save()
    let copy = try Project(root: root)
    copy.choose("room:2", open: true)
    XCTAssertEqual(copy.level?.rows, edited)
    copy.stroke([[9 * 80 + 79, 0]])
    XCTAssertFalse(copy.dirty)
    copy.cell = 780
    copy.choose("room:0", open: true)
    XCTAssertEqual(copy.level?.columns, 20)
    XCTAssertLessThan(copy.cell, 360)
  }

  @MainActor func testRoomToolsAndSaveRoutes() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let p = try objectFixture(root)
    let initial = p.files
    p.setRoomTool(.paint)
    p.nav.brush = 1
    p.activateCell(125)
    XCTAssertNotEqual(p.files, initial)
    let wall = p.files
    p.setRoomTool(.erase)
    p.activateCell(125)
    XCTAssertNil(p.pending)
    XCTAssertEqual(Array(try XCTUnwrap(p.level).rows[6])[5], "0")
    p.undo()
    XCTAssertEqual(wall, p.files)
    p.undo()
    p.updateSettings { $0.actorsLocked = true }
    p.startPlacement("player")
    XCTAssertNotEqual(p.nav.tool, .place)
    XCTAssertTrue(p.settings.actorsLocked)
    p.startPlacement("player", unlock: true)
    XCTAssertEqual(p.nav.tool, .place)
    XCTAssertFalse(p.settings.actorsLocked)
    p.setRoomTool(.select)
    XCTAssertNil(p.nav.placement)
    XCTAssertFalse(p.status.contains("Space places"))
    try p.newPicture("Draft", 8, 8, "")
    XCTAssertEqual(p.runTitle("Play"), "Save & Play")
    XCTAssertEqual(p.runTitle("Play & Inspect"), "Save, Play & Inspect")
    XCTAssertEqual(p.runTitle("Test"), "Save & Test")
    XCTAssertFalse(try p.finishClosing(.alertThirdButtonReturn))
    XCTAssertTrue(try p.finishClosing(.alertSecondButtonReturn))
    XCTAssertTrue(p.dirty)
    try p.prepareRun(saveFirst: true)
    XCTAssertFalse(p.dirty)
    XCTAssertFalse(p.trusted)
    XCTAssertEqual(p.runTitle("Play"), "Play")
    try p.drawPixels([0], shade: 1)
    XCTAssertTrue(try p.finishClosing(.alertFirstButtonReturn))
    XCTAssertFalse(p.dirty)
    try p.drawPixels([1], shade: 2)
    let url = root.appendingPathComponent(spriteSource)
    try Data("outside".utf8).write(to: url)
    XCTAssertThrowsError(try p.finishClosing(.alertFirstButtonReturn))
    XCTAssertThrowsError(try p.prepareRun(saveFirst: true))
    XCTAssertTrue(p.dirty)
    XCTAssertEqual(try Data(contentsOf: url), Data("outside".utf8))
  }

  @MainActor func testAssignableSpriteInPlayInputs() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let p = try objectFixture(root)
    let first = try XCTUnwrap(p.freeGamePairs.first)
    let initial = p.files
    XCTAssertThrowsError(
      try p.createGameSprite("Wrong", parent: "", assign: "player", states: false))
    XCTAssertEqual(p.files, initial)
    try p.createGameSprite("Gate light", parent: "", assign: "door", states: false)
    let id = try XCTUnwrap(p.selection?.key)
    XCTAssertEqual(p.tile, first)
    XCTAssertEqual(p.world?.definitions?.first(where: { $0.id == "door" })?.sprite, id)
    XCTAssertEqual(p.index.uses["door"]?.first?.actor.tile, first)
    try p.drawPixels([8], shade: 3)
    XCTAssertEqual(try p.pixels(first)[8], 3)
    XCTAssertEqual(try p.pixels(first + 1)[8], 3)
    p.undo()
    XCTAssertEqual(try p.pixels(first)[8], 0)
    p.undo(true)
    try p.prepareRun(saveFirst: true)
    let inputs = try BuildInputs(root)
    let compiled = try World.read(XCTUnwrap(inputs.files[worldFile]))
    XCTAssertEqual(Array(compiled.art[first])[8], "3")
    let q = try Project(root: root)
    XCTAssertEqual(q.index.uses["door"]?.first?.actor.tile, first)
    try q.createGameSprite("Two states", parent: "", assign: nil, states: true)
    try q.drawPixels([1], shade: 1)
    XCTAssertEqual(try q.pixels(q.tile + 1)[1], 0)
    XCTAssertNil(q.pending)
  }

  @MainActor func testPoseNavigationCopiesAndColorExport() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    _ = try objectFixture(root)
    let poses =
      #"[{"name":"Idle","tiles":[32,33,34,35]},{"name":"Walk left","tiles":[32,33,44,45]}]"#
    try Data(poses.utf8).write(to: root.appendingPathComponent(posesFile))
    let profile = #"{"version":1,"rooms":{"0":{"base":1}},"objects":{"32":0,"33":0,"44":0,"45":0}}"#
    try Data(profile.utf8).write(to: root.appendingPathComponent(GameColors.path))
    var bytes = Data(repeating: 0, count: 128)
    bytes.replaceSubrange(64..<72, with: [0, 0, 31, 0, 0xe0, 3, 0, 0x7c])
    try bytes.write(to: root.appendingPathComponent(GameColors.file))
    let p = try Project(root: root)
    p.reveal("sprite:walk")
    p.selectArt(73)
    let key = try XCTUnwrap(p.selection?.id)
    XCTAssertEqual(p.selection?.name, "Walk left")
    XCTAssertTrue(p.index.paths[key]?.hasSuffix("Walk left") == true)
    XCTAssertEqual(p.sharedQuadrants(73), [["Idle"], ["Idle"], [], []])
    p.nav.search = "Walk left"
    XCTAssertTrue(p.index.rows("Sprites", p.nav).contains(where: { $0.0.id == key }))
    p.reveal(key)
    XCTAssertEqual(p.tile, 73)
    p.nav.pinned = key
    p.showMap(.room)
    XCTAssertEqual(p.selection?.kind, "room")
    p.back()
    XCTAssertEqual(p.nav.selected, key)
    XCTAssertEqual(p.tile, 73)
    p.choose("flag:0")
    p.choose("workspace:budget")
    XCTAssertNil(p.selection)
    XCTAssertEqual(p.section, .budget)
    XCTAssertEqual(p.nav.pinned, key)
    p.back()
    XCTAssertEqual(p.nav.selected, "flag:0")
    p.back()
    XCTAssertEqual(p.tile, 73)
    XCTAssertEqual(try Project(root: root).tile, 73)
    try p.newPicture("Whole", 16, 16, "")
    let source = p.nav.selected
    try p.drawPixels([1], shade: 1)
    try p.drawPixels([2], shade: 2)
    try p.drawPixels([255], shade: 3)
    try p.apply(p.copyToPose(XCTUnwrap(p.picture), index: 1))
    p.reveal(key)
    let png = try XCTUnwrap(NSBitmapImageRep(data: p.exportFrame(.displayed)))
    // Check the file's sRGB samples directly, independent of the monitor profile.
    var samples = [Int](repeating: 0, count: 4)
    for (i, ch) in [1, 2, 255].enumerated() {
      png.getPixel(&samples, atX: ch % 16, y: ch / 16)
      var expected = [0, 0, 0, 255]
      expected[i] = 255
      XCTAssertEqual(samples, expected)
    }
    XCTAssertEqual(png.pixelsWide, 16)
    XCTAssertEqual(png.pixelsHigh, 16)
    XCTAssertEqual(png.colorAt(x: 0, y: 0)?.alphaComponent, 0)
    XCTAssertEqual(
      try XCTUnwrap(NSBitmapImageRep(data: p.exportFrame(.grayscale))).colorAt(x: 0, y: 0)?
        .alphaComponent, 1)
    p.reveal(source)
    try p.save()
    let q = try Project(root: root)
    try q.drawPixels([244], shade: 2)
    q.reveal(key)
    XCTAssertEqual(try q.pixels(73)[244], 0)
    q.reveal(source)
    try q.apply(q.updateCopies(XCTUnwrap(q.picture)))
    q.reveal(key)
    XCTAssertEqual(try q.pixels(73)[244], 2)
    q.undo()
    XCTAssertEqual(try q.pixels(73)[244], 0)
  }

  @MainActor func testDrawingCellCopyRetainsFolderAndScope() throws {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let p = try objectFixture(root)
    let parent = try XCTUnwrap(p.index.org.folders.first { $0.section == "Sprites" }).id
    try p.newPicture("Firefly", 8, 8, parent)
    let image = try XCTUnwrap(p.picture)
    let tile = try XCTUnwrap(p.freeGamePairs.first)
    let sprite = NamedSprite(
      id: "fly", name: "Glow", sheet: "light", role: "tiles", tile: tile, cells: [0, 0])
    let args: [String: Any] = [
      "sheet": ["id": "light", "name": "Light", "columns": 1, "rows": 1] as [String: Any],
      "sprites": [p.spriteFrame(sprite, [image.pixels, image.pixels])],
    ]
    let raw = try p.libraryChange("Copy", "import", args, file: ("sheet:light", parent))
    let patch = try p.recordingCells(raw, sprite: sprite, drawing: image)
    XCTAssertEqual(patch.scope?.selection, image.key)
    p.choose("room:0")
    XCTAssertThrowsError(try p.apply(patch))
    p.reveal(image.key)
    try p.apply(patch)
    try p.save()
    let q = try Project(root: root)
    XCTAssertEqual(q.index.org.membership["sheet:light"], parent)
    XCTAssertEqual(q.index.entries["sheet:light"]?.parent, "folder:" + parent)
    try q.drawPixels([4], shade: 2)
    XCTAssertEqual(Array(try XCTUnwrap(q.world?.art[tile]))[4], "0")
    try q.apply(q.updateCopies(XCTUnwrap(q.picture)))
    for n in sprite.tiles { XCTAssertEqual(Array(try XCTUnwrap(q.world?.art[n]))[4], "2") }
    q.undo()
    XCTAssertEqual(Array(try XCTUnwrap(q.world?.art[tile]))[4], "0")
  }

  @MainActor func testVisualTemplateDefault() {
    let choice = TemplateChoice()
    XCTAssertEqual(choice.selected, .objects)
    XCTAssertEqual(choice.templates.first, .objects)
    XCTAssertEqual(Set(choice.templates), Set(GameStarter.allCases))
    XCTAssertTrue(choice.features.contains("folders"))
    XCTAssertTrue(choice.features.contains("monochrome"))
    choice.selected = .blank
    XCTAssertTrue(choice.features.contains("simpler"))
  }
}

extension StudioTests {
  @MainActor private func withDraftProject(_ run: (Project, URL) async throws -> Void) async throws
  {
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    let folder = try PrivateFiles.folder(
      "Drafts/" + Data(root.standardizedFileURL.path.utf8).fingerprint)
    defer {
      try? FileManager.default.removeItem(at: folder)
      try? FileManager.default.removeItem(at: root)
    }
    let p = try objectFixture(root)
    try p.beginDraftRecovery()
    try await run(p, folder)
  }

  @MainActor func testDraftRecoveryAfterIdle() async throws {
    try await withDraftProject { p, folder in
      XCTAssertThrowsError(try DraftRecovery(root: p.root))
      let original = p.files
      try p.newPicture("Firefly", 16, 16, "")
      try p.drawPixels([0, 1, 2], shade: 2)
      let drawing = p.files
      XCTAssertNil(try p.drafts?.read())
      for _ in 0..<60 {
        try await Task.sleep(for: .milliseconds(100))
        if try p.drafts?.read() != nil { break }
      }
      let copy = try XCTUnwrap(p.drafts?.read())
      XCTAssertEqual(copy.edits.keys.sorted(), [spriteSource])
      XCTAssertFalse(
        FileManager.default.fileExists(atPath: p.root.appendingPathComponent(spriteSource).path))
      let file = folder.appendingPathComponent("draft.plist")
      let attributes = try FileManager.default.attributesOfItem(atPath: file.path)
      XCTAssertEqual((attributes[.posixPermissions] as? NSNumber)?.intValue, 0o600)
      p.drafts = nil  // Simulate loss of the window without its close delegate.
      let reopened = try Project(root: p.root)
      XCTAssertEqual(reopened.files, original)
      reopened.trusted = true
      var compared = false
      try reopened.beginDraftRecovery { alert in
        guard let scroll = alert.accessoryView as? NSScrollView else {
          XCTAssertEqual(alert.buttons[1].title, "Compare Changes")
          return .alertSecondButtonReturn
        }
        XCTAssertTrue((scroll.documentView as? NSTextView)?.string.contains("Firefly") == true)
        compared = true
        XCTAssertEqual(alert.buttons.first?.title, "Restore Draft")
        return .alertFirstButtonReturn
      }
      XCTAssertTrue(compared)
      XCTAssertFalse(reopened.trusted)
      XCTAssertEqual(reopened.files, drawing)
      XCTAssertTrue(reopened.dirty)
      XCTAssertNotNil(try reopened.drafts?.read())
      reopened.undo()
      XCTAssertEqual(reopened.files, original)
      XCTAssertNil(try reopened.drafts?.read())
      reopened.undo(true)
      try reopened.save()
      XCTAssertNil(try reopened.drafts?.read())
      XCTAssertEqual(try Project(root: p.root).files, drawing)
      XCTAssertEqual(copy.state(in: reopened), .saved)
    }
  }

  @MainActor func testDraftDeadlineAndDiscard() async throws {
    try await withDraftProject { p, _ in
      try p.newRoom("Garden", 12, 10, "")
      let recovery = try XCTUnwrap(p.drafts)
      let now = ContinuousClock.now
      for i in 1..<30 { recovery.schedule(p, now: now.advanced(by: .seconds(i))) }
      XCTAssertNil(try recovery.read())
      recovery.schedule(p, now: now.advanced(by: .seconds(30)))
      let snapshot = try XCTUnwrap(recovery.read())
      XCTAssertEqual(snapshot.edits[worldFile], p.files[worldFile])
      XCTAssertFalse(try p.finishClosing(.alertThirdButtonReturn))
      XCTAssertNotNil(try recovery.read())
      try p.newPicture("Spark", 8, 8, "")
      recovery.schedule(p, now: now.advanced(by: .seconds(60)))
      // A second window can still cancel Quit after Discard was chosen here.
      XCTAssertTrue(try p.finishClosing(.alertSecondButtonReturn))
      XCTAssertNotNil(try recovery.read())
      p.endDraftRecovery()
      XCTAssertNil(try recovery.read())
      XCTAssertFalse(try Project(root: p.root).dirty)
    }
  }

  @MainActor func testDraftExternalEditsAndInterruptedWrite() async throws {
    try await withDraftProject { p, folder in
      let file = "src/game.rs"
      let url = p.root.appendingPathComponent(file)
      let old = try XCTUnwrap(p.files[file])
      let draft = old + Data("// draft\n".utf8)
      let external = old + Data("// changed on disk\n".utf8)
      try p.apply(p.change("Edit code", [file: draft]))
      let recovery = try XCTUnwrap(p.drafts)
      recovery.schedule(p, now: ContinuousClock.now.advanced(by: .seconds(31)))
      _ = try XCTUnwrap(recovery.read())
      try Data("partial".utf8).write(to: folder.appendingPathComponent("next"))
      try external.write(to: url)
      XCTAssertThrowsError(try p.save())
      let snapshot = try XCTUnwrap(recovery.read())
      let other = try Project(root: p.root)
      XCTAssertEqual(snapshot.state(in: other), .conflict)
      XCTAssertTrue(snapshot.comparison(other).contains("changed on disk"))
      XCTAssertThrowsError(try snapshot.restore(into: other))
      XCTAssertEqual(try Data(contentsOf: url), external)
      let archive = try recovery.keepSeparately(snapshot)
      defer { try? FileManager.default.removeItem(at: archive) }
      XCTAssertEqual(try Data(contentsOf: archive.appendingPathComponent("1 game.rs")), draft)
      XCTAssertNil(try recovery.read())
    }
  }
}

extension StudioTests {
  @MainActor func testDraftPromptCancelDiscardAndCorruption() async throws {
    try await withDraftProject { p, folder in
      try p.newPicture("Star", 8, 8, "")
      p.drafts?.schedule(p, now: ContinuousClock.now.advanced(by: .seconds(31)))
      _ = try XCTUnwrap(p.drafts?.read())
      p.drafts = nil
      let reopened = try Project(root: p.root)
      XCTAssertThrowsError(try reopened.beginDraftRecovery { _ in .cancel })
      try reopened.beginDraftRecovery { alert in
        XCTAssertEqual(alert.buttons[2].title, "Discard Draft")
        return .alertThirdButtonReturn
      }
      XCTAssertNil(try reopened.drafts?.read())
      XCTAssertFalse(reopened.dirty)
      reopened.endDraftRecovery()
      let file = folder.appendingPathComponent("draft.plist")
      let bad = Data("truncated".utf8)
      try bad.write(to: file)
      XCTAssertThrowsError(try reopened.beginDraftRecovery { _ in .alertSecondButtonReturn })
      XCTAssertEqual(try Data(contentsOf: file), bad)
      XCTAssertNil(reopened.drafts)
    }
  }
}

extension StudioTests {
  @MainActor func testSynchronousHelperDoesNotReenterLayout() throws {
    // The authoring helper may resolve a world during a SwiftUI body update.
    // Force a gap between EOF and process exit to exercise the final wait.
    let observer = CFRunLoopObserverCreateWithHandler(
      nil, CFRunLoopActivity.entry.rawValue, false, 0
    ) { _, _ in XCTFail("Synchronous helper started a nested main run loop") }
    let loop = CFRunLoopGetMain()
    CFRunLoopAddObserver(loop, observer, .defaultMode)
    defer { CFRunLoopRemoveObserver(loop, observer, .defaultMode) }
    let output = try Run.execute(
      URL(fileURLWithPath: "/bin/sh"), ["-c", "printf done; exec 1>&-; sleep 0.1"], timeout: 3)
    XCTAssertEqual(output, Data("done".utf8))
  }
}

extension StudioTests {
  @MainActor func testAudioDraftAndBuildInputs() throws {
    guard let path = ProcessInfo.processInfo.environment["STUDIO_TEST_CLI"] else {
      throw XCTSkip("Requires the Objects starter.")
    }
    let cli = URL(fileURLWithPath: path)
    try Tools.requireAudio(cli)

    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let game = root.appendingPathComponent("audio")
    _ = try Run.execute(cli, ["new", "--template", "objects", game.path], showErrors: true)
    let p = try Project(root: game)
    XCTAssertTrue(p.standardBehavior)
    XCTAssertFalse(p.audition.active)
    let old = root.appendingPathComponent("old-rgb")
    let stub = """
      #!/bin/sh
      echo "$1" >> "$0.log"
      case "$1" in
        studio-world-version) echo 3 ;;
        studio-audio-version) echo 0 ;;
        *) exit 9 ;;
      esac
      """
    try Data(stub.utf8).write(to: old)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: old.path)
    p.trusted = true
    p.command(["play", "--inspect"], using: old)
    let deadline = Date().addingTimeInterval(10)
    while p.busy && Date() < deadline {
      RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.05))
    }
    XCTAssertFalse(p.busy)
    XCTAssertTrue(p.buildLog.contains("audio v1"), p.buildLog)
    XCTAssertTrue(p.launches.isEmpty)
    XCTAssertEqual(
      try String(contentsOf: old.appendingPathExtension("log"), encoding: .utf8),
      "studio-world-version\nstudio-audio-version\n")
    p.showLog = false
    let baseline = try BuildInputs(game).digest
    p.addTestCell()
    var b = try XCTUnwrap(p.audio)
    // Exercise the same commands as the step strip, roll and tracker on blank drafts.
    b.sounds.append(SoundAsset(name: "Blank"))
    b.songs.append(SongAsset(name: "Blank song"))
    try p.audioEdit("New assets", b)
    func steps() throws -> SoundEditor {
      let draft = try XCTUnwrap(p.audio)
      return SoundEditor(p: p, b: draft, s: try XCTUnwrap(draft.sounds.last), output: p.audition)
    }
    func music() throws -> MusicEditor {
      let draft = try XCTUnwrap(p.audio)
      return MusicEditor(p: p, b: draft, s: try XCTUnwrap(draft.songs.last), output: p.audition)
    }
    try steps().insert(1750)
    try steps().step { $0.ticks = 5 }
    try steps().insert(-2)
    try steps().insert(-1)
    XCTAssertEqual(try steps().s.steps.map(\.pitch), [1750, -1, -2])
    XCTAssertEqual(try steps().s.ticks, 11)
    try music().add(0, 1750, through: 3)
    XCTAssertTrue(try music().cellText(0, 0).contains("A4"))
    XCTAssertEqual(try music().cellText(4, 0), "CUT")
    let onset = try XCTUnwrap(music().part.cells.first)
    try music().moveNote(onset, first: 1, last: 6, pitch: 1750)
    XCTAssertEqual(try music().cellText(7, 0), "CUT")
    try music().edit("Repeat") {
      $0.order.append($0.order[0])
      $0.loopStart = 1
    }
    try music().makeUnique()
    XCTAssertEqual(try music().s.patterns.count, 2)
    try music().shift(1)
    XCTAssertEqual(try music().s.loopStart, 0)
    p.undo()
    XCTAssertEqual(try music().s.loopStart, 1)
    try p.save()
    XCTAssertEqual(try Project(root: game).audio, p.audio)
    b.sounds.removeLast()
    b.songs.removeLast()
    let sound = SoundAsset(
      name: "Test",
      steps: [SoundStep(ticks: 3), SoundStep(ticks: 4, pitch: -2), SoundStep(ticks: 5)])
    b.sounds.append(sound)
    var song = SongAsset(name: "Test signal")
    for voice in song.instruments {
      song.patterns[0].cells.append(
        MusicCell(row: 0, channel: voice.channel, pitch: 1600, instrument: voice.id))
    }
    var end = song.patterns[0]
    end.name = "Ending"
    end.id = "ending"
    end.cells.append(MusicCell(row: 4, channel: 1, pitch: -1, instrument: song.instruments[1].id))
    song.patterns.append(end)
    song.order += [song.order[0], end.id]
    song.loopStart = 1
    b.songs.append(song)
    b.set(AudioLink(target: "object:test-power", event: "success", sound: sound.id))
    b.set(AudioLink(target: "room:0", event: "enter", music: "play:" + song.id))
    let local = AudioLink(
      target: "instance:local", event: "success", sound: "denied", music: "once:" + song.id)
    b.set(local)
    b.set(AudioLink(target: "instance:patrol", event: "hit", sound: sound.id, music: "stop"))
    b.set(AudioLink(target: "object:test-power", event: "locked", sound: "denied", music: "return"))
    try p.audioEdit("Compose and assign", b)
    let duplicate: [String: Any] = [
      "id": "copied", "x": 8, "y": 9, "definition": "test-power", "overrides": [String: Int](),
    ]
    try p.apply(
      p.libraryChange("Paste", "place", ["roomID": 0, "item": duplicate], copying: "local"))
    XCTAssertEqual(p.audio?.link("instance:copied", "success").music, local.music)
    try p.apply(p.libraryChange("Reorder", "order", ["id": 1, "index": 0]))
    XCTAssertEqual(p.audio?.link("room:0", "enter").track, song.id)
    try p.modifyAudio(XCTUnwrap(p.index.entries["sound:" + sound.id]), nil, replacement: "confirm")
    try p.apply(XCTUnwrap(p.pending))
    p.pending = nil
    XCTAssertEqual(p.audio?.link("instance:patrol", "hit").sound, "confirm")
    try p.save()
    XCTAssertEqual(try Project(root: game).audio, p.audio)
    p.undo()
    p.undo()
    p.undo()
    XCTAssertEqual(p.audio, b)
    let nextID = try XCTUnwrap(p.world?.nextID)
    try p.apply(
      p.libraryChange(
        "Copy", "room", ["copy": 1, "name": "Copy", "id": "clone"], file: ("room:\(nextID)", "")))
    let copies = try XCTUnwrap(p.world?.rooms.last?.objects)
    let sentry = try XCTUnwrap(copies.first { $0.definition == "guard" }?.id)
    XCTAssertEqual(p.audio?.link("instance:" + sentry, "hit").music, "stop")
    let cell = try XCTUnwrap(copies.first { $0.definition == "test-power" }?.id)
    XCTAssertEqual(p.audio?.link("instance:" + cell, "success").music, local.music)
    try p.apply(p.libraryChange("Delete", "delete", ["id": nextID, "collection": "rooms"]))
    XCTAssertNil(p.audio?.link("instance:" + sentry, "hit").sound)
    p.undo()
    try p.apply(p.libraryChange("Remove", "remove", ["id": cell]))
    XCTAssertNil(p.audio?.link("instance:" + cell, "success").music)
    p.undo()
    p.undo()
    XCTAssertEqual(p.audio, b)
    try p.apply(
      p.libraryChange(
        "Duplicate", "duplicate", ["name": "Battery", "id": "test-power", "newID": "battery"]))
    XCTAssertEqual(p.audio?.link("object:battery", "locked").music, "return")
    try p.apply(
      p.libraryChange("Delete", "delete", ["id": "battery", "collection": "definitions"]))
    XCTAssertNil(p.audio?.link("object:battery", "locked").music)
    p.undo()
    var changed = try XCTUnwrap(p.audio)
    changed.set(AudioLink(target: "object:battery", event: "success", sound: "hit", music: "stop"))
    try p.audioEdit("Change defaults", changed)
    try p.apply(p.libraryChange("Link", "group", ["id": "dock", "newID": "battery"]))
    XCTAssertEqual(p.audio?.link("instance:dock", "success").sound, sound.id)
    XCTAssertEqual(p.audio?.link("instance:dock", "success").music, "continue")
    p.undo()
    p.undo()
    p.undo()
    XCTAssertEqual(p.audio, b)
    XCTAssertEqual(p.audioReport?.assets[song.id]?.channels, 15)
    XCTAssertEqual(p.audioReport?.assets[sound.id]?.ticks, 12)
    XCTAssertEqual(b.resolved("instance:dock", "success", "object:test-power").sound, sound.id)
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 1160, height: 760),
      styleMask: [.titled, .closable, .resizable],
      backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    defer { window.close() }
    let view = NSHostingView(
      rootView: Workspace(project: p).background(Color(nsColor: .windowBackgroundColor)))
    window.contentView = view
    for (kind, key) in [
      ("sound", sound.id), ("song", song.id), ("instance", "local"), ("room", "0"),
    ] {
      p.reveal(kind + ":" + key)
      view.layoutSubtreeIfNeeded()
      RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.15))
      XCTAssertLessThanOrEqual(view.fittingSize.width, 1160, kind)
      if let folder = ProcessInfo.processInfo.environment["STUDIO_AUDIO_EVIDENCE"] {
        let rep = try XCTUnwrap(view.bitmapImageRepForCachingDisplay(in: view.bounds))
        view.cacheDisplay(in: view.bounds, to: rep)
        let url = URL(fileURLWithPath: folder).appendingPathComponent(kind + ".png")
        try rep.representation(using: .png, properties: [:])?.write(
          to: url, options: .withoutOverwriting)
      }
    }
    if ProcessInfo.processInfo.environment["STUDIO_AUDIO_PLAYBACK"] == "1" {
      for music in [false, true] {
        p.audition.play(
          p, book: b, sound: music ? "" : sound.id, song: music ? song.id : "", ticks: 64,
          loop: true)
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.5))
        XCTAssertTrue(p.audition.active, p.status)
        p.audition.toggle()
        XCTAssertTrue(p.audition.paused)
        let paused = p.audition.tick
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
        XCTAssertEqual(p.audition.tick, paused)
        p.audition.toggle()
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
        XCTAssertNotEqual(p.audition.tick, paused)
        p.audition.stop()
        XCTAssertFalse(p.audition.active)
      }
    }
    p.reveal("song:" + song.id)
    XCTAssertEqual(p.selection?.name, song.name)
    p.reveal("instance:local")
    try p.apply(
      p.libraryChange(
        "Make Unique", "unique", ["id": "local", "newID": "private", "name": "Private"]))
    XCTAssertEqual(p.audio?.link("object:private", "success").music, local.music)
    p.undo()
    XCTAssertEqual(p.audio, b)
    var reset = local
    reset.sound = nil
    b.set(reset)
    try p.audioEdit("Reset sound", b)
    XCTAssertEqual(
      p.audio?.resolved(local.target, local.event, "object:test-power").sound, sound.id)
    XCTAssertEqual(p.audio?.link(local.target, local.event).music, local.music)
    p.undo()
    XCTAssertEqual(p.audio?.link(local.target, local.event), local)
    try p.save()
    let next = try Project(root: game)
    XCTAssertEqual(next.audio, p.audio)
    let inputs = try BuildInputs(game)
    XCTAssertNotEqual(inputs.digest, baseline)
    XCTAssertEqual(inputs.files[audioFile], p.files[audioFile])
    try Data([42]).write(to: game.appendingPathComponent("assets/audio.bin"))
    XCTAssertEqual(try BuildInputs(game).digest, inputs.digest)
    try next.audioEdit("Reset", b)
    let recovered = try Project(root: game)
    func snapshot(_ book: Data) -> DraftSnapshot {
      DraftSnapshot(
        version: 1, date: Date(), project: recovered.identity,
        baseline: recovered.saved.mapValues(\.fingerprint), mapping: recovered.draftMapping,
        edits: [audioFile: book])
    }
    var invalid = b
    invalid.set(AudioLink(target: "room:0", event: "enter", music: "play:missing"))
    XCTAssertThrowsError(try snapshot(invalid.data()).restore(into: recovered))
    XCTAssertFalse(recovered.dirty)
    try snapshot(b.data()).restore(into: recovered)
    XCTAssertEqual(recovered.audio, b)
    recovered.undo()
    XCTAssertFalse(recovered.dirty)
    try Data("external edit".utf8).write(to: game.appendingPathComponent(audioFile))
    XCTAssertThrowsError(try next.save())
    XCTAssertTrue(next.dirty)
    XCTAssertEqual(next.audio, b)
    XCTAssertThrowsError(try Project(root: game))
  }

  @MainActor func testAudioAdoption() async throws {
    guard let path = ProcessInfo.processInfo.environment["STUDIO_LEGACY_OBJECTS"] else {
      throw XCTSkip("Requires an original c663c784 Objects game.")
    }
    let root = try PrivateFiles.folder("StudioTests/" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let original = root.appendingPathComponent("source")
    try BuildInputs(URL(fileURLWithPath: path)).stage(in: original)
    let copy = root.appendingPathComponent("copy")
    let digest = try BuildInputs(original).digest
    let p = try Project(root: original)
    XCTAssertTrue(p.canAdoptAudio)
    try await p.convert(to: copy)
    XCTAssertEqual(digest, try BuildInputs(original).digest)
    let q = try Project(root: copy)
    XCTAssertEqual(q.audio?.sounds.count, 3)
    XCTAssertTrue(q.standardBehavior)
    XCTAssertEqual(q.files[worldFile], p.files[worldFile])
    if let tool = ProcessInfo.processInfo.environment["STUDIO_TEST_CLI"] {
      _ = try Run.execute(
        URL(fileURLWithPath: tool), ["test", "tests/smoke.json", "--compare"], directory: copy,
        timeout: 240, showErrors: true)
    }
    for key in [
      interactionFile, "src/game.rs", "crates/rgb-game/src/lib.rs", "tools/rom/src/assets.rs",
      "Cargo.toml",
    ] {
      let file = original.appendingPathComponent(key)
      let bytes = try Data(contentsOf: file)
      try (bytes + Data("\n// custom".utf8)).write(to: file)
      let blocked = root.appendingPathComponent("blocked")
      do {
        let changed = try Project(root: original)
        try await changed.convert(to: blocked)
        XCTFail("Replaced custom input " + key)
      } catch {
        XCTAssertFalse(FileManager.default.fileExists(atPath: blocked.path), key)
      }
      try bytes.write(to: file)
    }
    XCTAssertEqual(try BuildInputs(original).digest, digest)
  }
}
