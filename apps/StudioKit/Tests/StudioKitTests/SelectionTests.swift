import XCTest
@testable import StudioKit

final class SelectionTests: XCTestCase {
    func testScale() {
        for scale in [1.0, 2.0, 3.0, 4.0] {
            let size = CGSize(width: 160*scale, height: 144*scale)
            for p in [CGPoint(x:72,y:64),CGPoint(x:79,y:71),CGPoint(x:80,y:72)] {
                XCTAssertEqual(Capture.pixel(CGPoint(x:p.x*scale,y:p.y*scale), in:size),p)
            }
            XCTAssertNil(Capture.pixel(CGPoint(x:-1,y:3), in:size))
            XCTAssertNil(Capture.pixel(CGPoint(x:size.width,y:0), in:size))
        }
    }
    func testNoLinkedOrEscapingFiles() throws {
        let folder = FileManager.default.temporaryDirectory.resolvingSymlinksInPath().appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at:folder, withIntermediateDirectories:false)
        defer { try? FileManager.default.removeItem(at:folder) }
        try Data([1,2]).write(to:folder.appendingPathComponent("file"))
        try FileManager.default.createSymbolicLink(atPath:folder.path+"/loop",withDestinationPath:folder.path)
        XCTAssertEqual(try SourceFile.read("file", in:folder).bytes,Data([1,2]))
        for path in ["loop/file","../file","/file","./file","file/","file\u{0}"] {
            XCTAssertThrowsError(try SourceFile.read(path, in:folder))
        }
    }
}
