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
}
