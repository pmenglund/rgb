import AVFoundation
import Combine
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

extension ConsoleTests {
  @MainActor func testCartridgePresenceUpdatesTheOpenButton() throws {
    let player = Player()
    var presence: [Bool] = []
    let changes = player.$game.sink { presence.append($0 != nil) }
    defer { changes.cancel() }
    try player.open(lanternFixture(), running: false)
    player.close()
    XCTAssertEqual(presence, [false, true, false])
  }

  @MainActor func testPictureChangesStayLocalAndIdenticalFramesReuseTheImage() throws {
    let player = Player()
    var consoleChanges = 0
    var pictureChanges = 0
    let console = player.objectWillChange.sink { consoleChanges += 1 }
    let lcd = player.lcd.objectWillChange.sink { pictureChanges += 1 }
    defer {
      console.cancel()
      lcd.cancel()
    }

    var data = Data(repeating: 0, count: 160 * 144 * 3)
    player.lcd.display(data)
    let first = try XCTUnwrap(player.image)
    player.lcd.display(Data(repeating: 0, count: data.count))
    XCTAssertTrue(first === player.image)
    XCTAssertEqual(pictureChanges, 1)
    data[data.count - 1] = 255
    player.lcd.display(data)
    let last = try XCTUnwrap(player.image)
    XCTAssertTrue(first !== last)
    XCTAssertEqual(last.dataProvider?.data as Data?, data)
    XCTAssertEqual((first.dataProvider?.data as Data?)?.last, 0)
    XCTAssertEqual(pictureChanges, 2)
    XCTAssertEqual(consoleChanges, 0)

    player.lcd.clear()
    XCTAssertNil(player.image)
    player.lcd.display(data)
    XCTAssertTrue(last !== player.image)
    XCTAssertEqual(pictureChanges, 4)
    XCTAssertEqual(consoleChanges, 0)
  }

  @MainActor func testStereoConversionAndGameAudio() throws {
    XCTAssertNil(PocketAudio.buffer([]))
    XCTAssertNil(PocketAudio.buffer([1]))
    let buffer = try XCTUnwrap(PocketAudio.buffer([32767, -32768, 0, 16384]))
    XCTAssertEqual(buffer.format.sampleRate, 48000)
    XCTAssertEqual(buffer.frameLength, 2)
    let pcm = try XCTUnwrap(buffer.floatChannelData)
    XCTAssertEqual(pcm[0][0], 32767 / Float(32768))
    XCTAssertEqual(pcm[0][1], 0)
    XCTAssertEqual(pcm[1][0], -1)
    XCTAssertEqual(pcm[1][1], 0.5)

    let url = FileManager.default.temporaryDirectory.appendingPathComponent("\(UUID()).gbc")
    var rom = Data(count: 512 * 1024)
    rom[0x143] = 0xc0
    rom[0x147] = 0x19
    rom[0x148] = 4
    rom[0x14d] = rom[0x134...0x14c].reduce(UInt8(0)) { $0 &- $1 &- 1 }
    // Route channel 1 left, trigger a pulse and leave the machine in a loop.
    let program: [UInt8] = [
      0x3e, 0x10, 0xe0, 0x25, 0x3e, 0xf0, 0xe0, 0x12, 0xaf, 0xe0, 0x13,
      0x3e, 0x87, 0xe0, 0x14, 0x18, 0xfe,
    ]
    rom.replaceSubrange(0x100..<(0x100 + program.count), with: program)
    try rom.write(to: url)
    defer { try? FileManager.default.removeItem(at: url) }
    let game = try Game(rom: url, historySeconds: 0, sharing: false)
    XCTAssertTrue(try game.audio().isEmpty)
    try game.step()
    let samples = try game.audio()
    XCTAssertEqual(samples.count, 2 * (70224 * 48000 / 4194304))
    XCTAssertTrue(stride(from: 0, to: samples.count, by: 2).contains { samples[$0] > 0 })
    XCTAssertTrue(stride(from: 1, to: samples.count, by: 2).allSatisfy { samples[$0] == 0 })
    XCTAssertTrue(try game.audio().isEmpty)

    // Delay the first drain until the replay has already completed. A
    // one-frame recording is shorter than the normal two-frame prebuffer.
    let bundle = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try game.exportReplay(to: bundle, frames: [1])
    defer { try? FileManager.default.removeItem(at: bundle) }
    for paced in [true, false] {
      let replay = try Game(replaying: game, bundle: bundle, paced: paced)
      let deadline = Date(timeIntervalSinceNow: 2)
      while try replay.status().running != 0 && Date() < deadline {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01))
      }
      let last = try replay.display(after: 0)
      XCTAssertEqual(last.status.running, 0)
      XCTAssertEqual(last.status.frame, 1)
      XCTAssertEqual(last.samples, paced ? samples : [])
      XCTAssertTrue(try replay.audio().isEmpty)
    }
    try game.run(true)
    try game.run(false)
    XCTAssertTrue(try game.audio().isEmpty)
  }
}


extension ConsoleTests {
  @MainActor func testShortReplayPlaysItsTailEvenAfterAnEarlierDrain() throws {
    try XCTSkipUnless(PocketAudio.mixerAvailable, "Mac audio component registry unavailable")
    let samples: [Int16] = (0..<800).flatMap { i -> [Int16] in
      [i % 64 < 32 ? 8192 : -8192, 0]
    }
    let format = try XCTUnwrap(PocketAudio.buffer(samples)).format
    for earlierDrain in [false, true] {
      let audio = PocketAudio()
      let engine = AVAudioEngine()
      try audio.prepare(engine, format: format)
      try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 1024)
      try engine.start()
      defer { audio.stop() }
      if earlierDrain { audio.enqueue(samples) }
      audio.enqueue(earlierDrain ? [] : samples, final: true)
      let mixed = try XCTUnwrap(AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 800))
      let result = try engine.renderOffline(800, to: mixed)
      XCTAssertEqual(result, .success)
      XCTAssertEqual(mixed.frameLength, 800)
      let data = try XCTUnwrap(mixed.floatChannelData)
      XCTAssertEqual(abs(data[0][799]), 0.25, accuracy: 0.001)
      XCTAssertEqual(data[1][799], 0)
    }
  }
}

extension ConsoleTests {
  @MainActor func testInspectorCyclesOverlappingTargets() throws {
    let model = PocketInspector()
    let field = try JSONDecoder().decode(
      Observation.Field.self, from: Data(#"{"type":"bool","value":true}"#.utf8))
    let state = Observation(
      version: 1, session: "s", run: "r", engine: "e", rom: "a", descriptor: "b",
      frame: 16, first: 1, cycle: 100, buttons: 0,
      game: .init(available: true, game_update: 14, objects: ["door": ["open": field]]))
    model.capture = Capture(state: state, rgb: Data())
    model.cycle(backward: true)
    XCTAssertNil(model.item)
    model.options = ["Player", "Door"].map { name in
      PickTarget(
        id: name.lowercased(), name: name, room: "Pressure Plate", layer: "Room",
        order: name == "Player" ? 1 : 0, x: 72, y: 64, w: 8, h: 8,
        column: nil, row: nil, lifetime: nil, scale: nil,
        fields: name == "Door" ? ["door.open"] : [], links: [])
    }
    model.notice = "Choose an object to inspect."
    model.cycle(backward: false)
    XCTAssertEqual(model.selected, "player")
    XCTAssertEqual(model.notice, "")
    model.cycle(backward: false)
    XCTAssertEqual(model.selected, "door")
    XCTAssertEqual(model.item?.summary(state), "Pressure Plate · Room · Door · door.open = true")
    XCTAssertEqual(model.outline, CGRect(x: 72, y: 64, width: 8, height: 8))
    model.cycle(backward: false)
    XCTAssertEqual(model.selected, "player")
    model.cycle(backward: true)
    XCTAssertEqual(model.selected, "door")
    model.busy = true
    model.cycle(backward: true)
    XCTAssertEqual(model.selected, "door")
    model.busy = false
    model.notice = "Choose an object to inspect."
    model.select("")
    XCTAssertTrue(model.notice.isEmpty)
    XCTAssertNil(model.item)
    model.cycle(backward: true)
    XCTAssertEqual(model.selected, "door")
    model.notice = "History unavailable."
    model.select("player")
    model.select("unknown")
    XCTAssertEqual(model.notice, "History unavailable.")
    XCTAssertEqual(model.selected, "player")
    XCTAssertFalse(model.canCycle)
  }

  @MainActor func testInspectorReopenAndRetainedFrame() throws {
    let url = try lanternFixture()
    let a = try Game(rom: url, historySeconds: 5, sharing: false)
    let b = try Game(rom: url, historySeconds: 5, sharing: false)
    defer { try? a.close(); try? b.close() }
    try a.step()
    try a.step()
    try b.step()
    let first = try a.inspect(1)
    XCTAssertEqual(first.state.frame, 1)
    XCTAssertEqual(first.rgb, try a.inspect(1).rgb)
    XCTAssertTrue(first.state.sameRun(as: try a.inspect(2).state))
    XCTAssertFalse(first.state.sameRun(as: try b.inspect(1).state))
    XCTAssertThrowsError(try b.inspect(2))
    XCTAssertEqual(try a.exportBounds(), 1...2)
  }
}
