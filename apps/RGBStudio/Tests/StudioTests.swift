import XCTest
@testable import RGBStudio

final class StudioTests: XCTestCase {
    @MainActor func testOpenIsDataOnly() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at:root.appendingPathComponent("src"),withIntermediateDirectories:true)
        defer { try? FileManager.default.removeItem(at:root) }
        try Data("rgb-starter-v2\n".utf8).write(to:root.appendingPathComponent(".rgb-project"))
        try Data("fn main() {}".utf8).write(to:root.appendingPathComponent("src/game.rs"))
        let before = try FileManager.default.contentsOfDirectory(atPath:root.path).sorted()
        let p = try Project(root:root)
        XCTAssertFalse(p.dirty)
        XCTAssertEqual(p.text(p.source),"fn main() {}")
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath:root.path).sorted(),before)
    }

    @MainActor func testSaveUndoAndFailure() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at:root.appendingPathComponent("src"),withIntermediateDirectories:true)
        defer { try? FileManager.default.removeItem(at:root) }
        try Data("rgb-starter-v2\n".utf8).write(to:root.appendingPathComponent(".rgb-project"))
        for name in ["game","lib"] { try Data("old".utf8).write(to:root.appendingPathComponent("src/\(name).rs")) }
        let p = try Project(root:root)
        let patch = try p.change("Together",["src/game.rs":Data("a".utf8),"src/lib.rs":Data("b".utf8)])
        try p.apply(patch)
        let save = try SaveTransaction(root:root,identity:p.identity)
        XCTAssertThrowsError(try save.save(original:p.original,files:p.files){ if $0 == 1 { throw StudioError("injected") } })
        try p.verifyDisk()
        XCTAssertEqual(p.files,patch.after)
        try p.save()
        p.undo()
        XCTAssertEqual(p.files,patch.before)
        p.undo(true)
        XCTAssertEqual(p.files,patch.after)
        XCTAssertThrowsError(try p.apply(patch))
        p.edit(Data("draft".utf8),file:"src/lib.rs")
        try Data("external".utf8).write(to:root.appendingPathComponent("src/lib.rs"))
        XCTAssertThrowsError(try p.save())
        XCTAssertEqual(p.text("src/lib.rs"),"draft")
        XCTAssertEqual(try Data(contentsOf:root.appendingPathComponent("src/lib.rs")),Data("external".utf8))
    }
    @MainActor func testScopedMotionAndBadge() throws {
        let fm = FileManager.default
        let base = URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let template = base.appendingPathComponent("examples/pressure-plate-rom/templates")
        let root = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try fm.createDirectory(at:root.appendingPathComponent("src"),withIntermediateDirectories:true)
        try fm.createDirectory(at:root.appendingPathComponent("assets"),withIntermediateDirectories:true)
        defer { try? fm.removeItem(at:root) }
        try Data("rgb-starter-v2\n".utf8).write(to:root.appendingPathComponent(".rgb-project"))
        try Data("fn test() {}".utf8).write(to:root.appendingPathComponent("src/game.rs"))
        try fm.copyItem(at:template.appendingPathComponent("relay/assets/studio.json"),to:root.appendingPathComponent(worldFile))
        let p=try Project(root:root)
        p.room=1;p.slot=4
        XCTAssertEqual(p.actor?.x,7)
        let original=p.files
        p.askMove()
        let reply=try XCTUnwrap(p.evidence?.receive)
        p.room=2
        XCTAssertThrowsError(try reply("14"))
        XCTAssertThrowsError(try reply("8\n9"))
        try reply("8")
        try p.apply(try XCTUnwrap(p.pending))
        XCTAssertEqual(p.world?.rooms[1].objects?[4].x,8)
        XCTAssertThrowsError(try reply("8"))
        XCTAssertEqual(p.world?.sentries.count,14)
        try p.save()
        p.undo()
        XCTAssertEqual(p.files,original)
        try p.save()
        try fm.removeItem(at:root.appendingPathComponent(worldFile))
        try fm.copyItem(at:template.appendingPathComponent("player.png"),to:root.appendingPathComponent(playerFile))
        let q=try Project(root:root)
        q.selectedPixels=[27,28,35,36]
        q.askArt()
        let patch=try XCTUnwrap(q.evidence?.receive)
        XCTAssertThrowsError(try patch("[[27,0],[55,1]]"))
        XCTAssertNil(q.pending)
        let prior=try q.pixels(2)
        try patch("[[27,\((prior[27]+1)%4)]]")
        try q.apply(try XCTUnwrap(q.pending))
        let after=try q.pixels(2)
        XCTAssertEqual(after.indices.filter{prior[$0] != after[$0]},[27])
    }
    func testInheritanceAndLinks() throws {
        var rules=try GuardRules(Data("200001111\n".utf8))
        rules.values[1]=3
        rules.values[0]=4
        rules=try GuardRules(rules.data)
        XCTAssertEqual(rules.speeds,[3,4,4,4])
        rules.values[1]=0
        XCTAssertEqual(try GuardRules(rules.data).speeds,[4,4,4,4])
        XCTAssertThrowsError(try rules.linked([0,1,5]))
        XCTAssertEqual(try rules.linked([0,1,2]).data,Data("400001110\n".utf8))
    }
}
