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
}
