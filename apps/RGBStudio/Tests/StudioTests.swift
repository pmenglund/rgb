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
    @MainActor func testLayerBrushAndTiming() throws {
        let fm=FileManager.default
        let src=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("examples/pressure-plate-rom/templates/layers")
        let root=fm.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try fm.copyItem(at:src,to:root)
        defer {try? fm.removeItem(at:root)}
        try Data("rgb-starter-v2\n".utf8).write(to:root.appendingPathComponent(".rgb-project"))
        let p=try Project(root:root)
        let original=p.files
        for room in 0...1 {
            p.room=room
            p.cell=105
            let stamp=try p.stamp(remove:false)
            XCTAssertEqual(stamp.description,"(5, 4) → 20  (5, 5) → 19  (6, 5) → 24")
            try p.apply(stamp)
            XCTAssertThrowsError(try p.collision())
            p.cell=106
            let erase=try p.stamp(remove:true)
            XCTAssertEqual(erase.description,"(5, 5) → 17  (6, 5) → 0")
            try p.apply(erase)
            p.undo()
            XCTAssertEqual(p.files,stamp.after)
            try p.apply(p.stamp(remove:true))
        }
        p.updateSettings{$0.terrainLocked=true;$0.actorsLocked=true}
        XCTAssertThrowsError(try p.stamp(remove:false))
        XCTAssertThrowsError(try p.asset(worldFile,"remove",["slot":0],title:"Remove",description:""))
        try p.apply(p.asset(worldFile,"timing",["ticks":9,"frames":3],title:"Change timing",description:""))
        let before=p.files
        p.guides=true
        p.terrainVisible=false
        XCTAssertEqual(before,p.files)
        try p.save()
        let q=try Project(root:root)
        XCTAssertEqual(q.files[collisionFile],original[collisionFile])
        XCTAssertEqual(q.files,before)
        XCTAssertEqual(q.world?.ticks,9)
        XCTAssertEqual(q.world?.frames,3)
        XCTAssertTrue(q.settings.terrainLocked)
        XCTAssertTrue(q.terrainVisible)
    }
    func testMeasurementScope() throws {
        let sha=String(repeating:"1",count:64)
        func report(_ mode:String,_ route:String,_ line:Int) throws ->CartridgeReport {
            let data=try JSONSerialization.data(withJSONObject:["mode":mode,"route":route,"frames":30,"first_frame":1,"rom_sha256":sha,"sample":["line":line]])
            return try XCTUnwrap(CartridgeReport.read(data))
        }
        let a=try report("inspection","A",11)
        XCTAssertTrue(a.warning)
        XCTAssertTrue(try a.matches(report("inspection","A",10)))
        XCTAssertFalse(try a.matches(report("inspection","B",11)))
        XCTAssertFalse(try a.matches(report("preview","A",11)))
        XCTAssertFalse(try report("inspection","A",10).warning)
        XCTAssertTrue(a.context.contains("unknown"))
    }
}
