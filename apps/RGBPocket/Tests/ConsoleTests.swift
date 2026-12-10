import XCTest

@testable import RGBPocket

final class ConsoleTests: XCTestCase {
  private let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

  private func lanternFixture() throws -> URL {
    let path =
      ProcessInfo.processInfo.environment["RGB_POCKET_FIXTURES"] ?? "target/rgb-pocket/fixtures"
    let directory = URL(fileURLWithPath: path, isDirectory: true, relativeTo: root)
    let fixture = directory.appendingPathComponent("lantern-room.gb")
    return try XCTUnwrap(
      FileManager.default.isReadableFile(atPath: fixture.path) ? fixture : nil,
      "Missing \(fixture.path). Prepare the Pocket fixtures or set TEST_RUNNER_RGB_POCKET_FIXTURES."
    )
  }

  func testIntegerPixels() {
    for scale in [CGFloat(1), 2] {
      for width in 300...600 {
        let size = CGSize(width: CGFloat(width), height: CGFloat(width) * 1.7)
        let lcd = LCDLayout(enclosure: size, scale: scale)
        let zoom = lcd.size.width * scale / 160
        XCTAssertEqual(zoom, zoom.rounded())
        XCTAssertEqual(lcd.size.height * scale, 144 * zoom)
        XCTAssertEqual(lcd.origin.x * scale, (lcd.origin.x * scale).rounded())
        let screenY = (lcd.origin.y + lcd.faceOffset) * scale
        XCTAssertEqual(screenY, screenY.rounded())
        XCTAssertGreaterThanOrEqual(20 * CGFloat(width) / 400 + lcd.faceOffset, 32)
      }
    }
  }
}

extension ConsoleTests {
  @MainActor func testFaultKeepsLastPictureAndReportsLocationOnce() throws {
    let url = FileManager.default.temporaryDirectory.appendingPathComponent("\(UUID()).gb")
    var rom = Data(count: 32768)
    rom[0x14d] = 0xe7
    rom[0x100] = 0xd3
    try rom.write(to: url)
    defer { try? FileManager.default.removeItem(at: url) }
    let player = Player()
    defer { player.close() }
    func waitForFault() {
      let deadline = Date(timeIntervalSinceNow: 2)
      while !player.faulted && Date() < deadline {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01))
      }
      XCTAssertEqual(player.stateLabel, "Stopped")
      XCTAssertFalse(player.running)
    }
    try player.open(url)
    waitForFault()
    XCTAssertEqual(player.effective, 0)
    XCTAssertTrue(try XCTUnwrap(player.message).contains("PC 0x0100. No frame completed."))
    XCTAssertNil(player.image)
    XCTAssertFalse(player.canExport)
    player.message = nil

    // The same JOYP loop as the bridge test. Finish one frame, then press Right
    // before the main loop presents it. The fault must still display that frame.
    rom.replaceSubrange(0x100...0x106, with: [0xf0, 0, 0xe6, 1, 0x20, 0xfa, 0xd3])
    try rom.write(to: url)
    try player.open(url, running: false)
    XCTAssertFalse(player.faulted)
    let game = try XCTUnwrap(player.game)
    try game.step()
    try game.set(1)
    XCTAssertThrowsError(try game.step())
    waitForFault()
    XCTAssertTrue(try XCTUnwrap(player.message).contains("PC 0x0106. Last completed frame: 1."))
    XCTAssertEqual(player.effective, ButtonID.right.mask)
    XCTAssertEqual(player.effective, try game.status().buttons)
    XCTAssertEqual(player.frame, 1)
    XCTAssertNotNil(player.image)
    XCTAssertTrue(player.canExport)
    player.message = nil
    player.togglePause()
    player.grant()
    player.clear()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
    XCTAssertNil(player.message)
    XCTAssertTrue(player.manual)
    XCTAssertFalse(player.running)
    try player.open(url)
    XCTAssertTrue(player.running)
    XCTAssertFalse(player.faulted)
    XCTAssertEqual(player.effective, 0)
  }

  @MainActor func testHistoryPreferenceAppliesOnNextOpen() throws {
    let suite = "RGBPocketTests.\(UUID().uuidString)"
    let preferences = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { preferences.removePersistentDomain(forName: suite) }
    let player = Player(preferences: preferences)
    defer { player.close() }
    XCTAssertEqual(player.historySeconds, 10)
    let fixture = try lanternFixture()
    try player.open(fixture, running: false)
    let first = try XCTUnwrap(player.game)
    try first.step()
    player.historySeconds = 0
    try first.step()
    XCTAssertEqual(try first.exportBounds(), 1...2)
    XCTAssertEqual(Player(preferences: preferences).historySeconds, 0)
    try player.open(fixture, running: false)
    let latest = try XCTUnwrap(player.game)
    try latest.step()
    try latest.step()
    XCTAssertEqual(try latest.exportBounds(), 2...2)
    XCTAssertEqual(try first.picture().1, try latest.picture().1)
    player.historySeconds = 20
    player.historySeconds = 21
    XCTAssertEqual(player.historySeconds, 20)
    preferences.set(-1, forKey: "historySeconds")
    XCTAssertEqual(player.historySeconds, 10)
  }

  @MainActor func testCheckpointSelection() {
    let range: ClosedRange<UInt64> = 15...53
    XCTAssertEqual(AppDelegate.checkpoints("15, 16, 53", within: range), [15, 16, 53])
    XCTAssertEqual(AppDelegate.checkpoints("53", within: range), [53])
    for invalid in ["", "14", "54", "16, 15", "15, 15", "16,", "x", "18446744073709551616"] {
      XCTAssertNil(AppDelegate.checkpoints(invalid, within: range))
    }
  }

  func testAllInputBitsHaveDistinctAccessibleNames() {
    XCTAssertEqual(ButtonID.allCases.map(\.mask), [1, 2, 4, 8, 16, 32, 64, 128])
    XCTAssertEqual(
      ButtonID.allCases.map(\.label), ["Right", "Left", "Up", "Down", "A", "B", "Select", "Start"])
  }

  @MainActor func testOpenPreservesRunningCartridgeAndHandoffIsExclusive() throws {
    let fixture = try lanternFixture()
    let player = Player()
    defer { player.close() }
    try player.open(fixture)
    let game = try XCTUnwrap(player.game)
    XCTAssertThrowsError(try player.open(root.appendingPathComponent("Cargo.toml")))
    XCTAssertTrue(player.game === game)
    XCTAssertTrue(player.running)
    player.grant()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
    XCTAssertFalse(player.manual)
    XCTAssertThrowsError(try game.set(1))
    player.reclaim()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
    XCTAssertTrue(player.manual)
    XCTAssertFalse(player.running)
    XCTAssertEqual(player.effective, 0)
  }
}
