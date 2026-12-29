import XCTest

@testable import StudioKit

final class SelectionTests: XCTestCase {
  func testScale() {
    for scale in [1.0, 2.0, 3.0, 4.0] {
      let size = CGSize(width: 160 * scale, height: 144 * scale)
      for p in [CGPoint(x: 72, y: 64), CGPoint(x: 79, y: 71), CGPoint(x: 80, y: 72)] {
        XCTAssertEqual(Capture.pixel(CGPoint(x: p.x * scale, y: p.y * scale), in: size), p)
      }
      for backing in [1.0, 2.0] {
        let epsilon = 0.5 / backing
        for (x, y, inside) in [
          (72 * scale + epsilon, 64 * scale + epsilon, true),
          (80 * scale - epsilon, 72 * scale - epsilon, true),
          (72 * scale - epsilon, 64 * scale, false), (80 * scale, 71 * scale, false),
        ] {
          let pixel = Capture.pixel(CGPoint(x: x, y: y), in: size)!
          XCTAssertEqual(CGRect(x: 72, y: 64, width: 8, height: 8).contains(pixel), inside)
        }
      }
      XCTAssertNil(Capture.pixel(CGPoint(x: -1, y: 3), in: size))
      XCTAssertNil(Capture.pixel(CGPoint(x: size.width, y: 0), in: size))
    }
  }
  func testTraceStaysWithTheSelectedInstance() throws {
    func sample(_ n: UInt64, _ lifetime: Int, _ x: Int, _ room: Int = 1) throws -> Observation {
      let values = ["x": x, "y": 11, "life": lifetime, "room": room, "power": n == 13 ? 1 : 0]
      let objects = try JSONDecoder().decode(
        [String: Observation.Field].self,
        from: JSONSerialization.data(
          withJSONObject: values.mapValues { ["type": "u8", "value": $0] as [String: Any] }))
      return Observation(
        version: 1, session: "s", run: "r", engine: "e", rom: "a", descriptor: "b", frame: n,
        first: 1,
        cycle: n * 100, buttons: 0,
        game: .init(available: true, game_update: nil, objects: ["game": objects]))
    }
    let actor = PickTarget(
      id: "sentry", name: "Sentry", room: "Intake", layer: "Actors", order: 1, x: 0, y: 0, w: 8,
      h: 8,
      column: "game.x", row: "game.y", lifetime: "game.life", scale: 8,
      fields: ["game.x", "game.y"], links: [],
      roomField: "game.room", roomCode: 1, placement: 4)
    let old = try sample(10, 1, 7)
    let first = try sample(11, 2, 7)
    let moved = try sample(12, 2, 8)
    let end = try sample(13, 2, 9)
    let watch = PickTarget.watch(0, states: [first, end], endingAt: end)
    XCTAssertEqual(
      watch.suffix(3), ["Frame 11 · Lamp 1 off", "Frame 12 · unavailable", "Frame 13 · Lamp 1 on"])
    XCTAssertEqual(actor.bounds(first)?.minX, 56)
    XCTAssertEqual(actor.bounds(moved)?.minX, 64)
    XCTAssertEqual(actor.trace([old, first, moved, end], endingAt: end).count, 3)
    XCTAssertEqual(actor.trace([first, end], endingAt: end).count, 1)
    XCTAssertEqual(actor.trace([old], endingAt: end), [])
    let absent = try sample(12, 2, 255)
    XCTAssertNil(actor.bounds(absent))
    XCTAssertNil(actor.bounds(try sample(12, 2, 7, 2)))
    XCTAssertEqual(actor.trace([first, absent, end], endingAt: end).count, 1)
  }
  func testNoLinkedOrEscapingFiles() throws {
    let folder = FileManager.default.temporaryDirectory.resolvingSymlinksInPath()
      .appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: folder) }
    try Data([1, 2]).write(to: folder.appendingPathComponent("file"))
    try FileManager.default.createSymbolicLink(
      atPath: folder.path + "/loop", withDestinationPath: folder.path)
    XCTAssertEqual(try SourceFile.read("file", in: folder).bytes, Data([1, 2]))
    for path in ["loop/file", "../file", "/file", "./file", "file/", "file\u{0}"] {
      XCTAssertThrowsError(try SourceFile.read(path, in: folder))
    }
  }
}

extension SelectionTests {
  func testScrollingPickTargets() throws {
    func state(_ x: Int, _ y: Int) throws -> Observation {
      let values = ["column": x, "row": y]
      let fields = try JSONDecoder().decode(
        [String: Observation.Field].self,
        from: JSONSerialization.data(
          withJSONObject: values.mapValues { ["type": "u8", "value": $0] as [String: Any] }))
      return Observation(
        version: 1, session: "s", run: "r", engine: "e", rom: "a", descriptor: "b", frame: 1,
        first: 1, cycle: 100, buttons: 0,
        game: .init(available: true, game_update: nil, objects: ["game": fields]))
    }
    let actor = PickTarget(
      id: "player", name: "Player", room: "Field", layer: "Actors", order: 1, x: 0, y: 0, w: 8,
      h: 8, column: "game.column", row: "game.row", lifetime: nil, scale: 8, fields: [], links: [],
      mapColumns: 32, mapRows: 32)
    let door = PickTarget(
      id: "door", name: "Exit", room: "Field", layer: "Objects", order: 0, x: 240, y: 240, w: 8,
      h: 8, column: nil, row: nil, lifetime: nil, scale: nil, fields: [], links: [], mapColumns: 32,
      mapRows: 32)
    XCTAssertNil(door.bounds(try state(2, 9)))
    XCTAssertEqual(actor.bounds(try state(16, 16)), CGRect(x: 80, y: 72, width: 8, height: 8))
    XCTAssertEqual(door.bounds(try state(30, 30)), CGRect(x: 144, y: 128, width: 8, height: 8))
    XCTAssertEqual(actor.bounds(try state(30, 30)), door.bounds(try state(30, 30)))
    XCTAssertNil(actor.bounds(try state(43, 30)))
  }
}
