// Native offline check. Build with the app sources and -D POCKET_EXERCISE.
import AppKit
import AVFoundation
import CryptoKit
import SwiftUI

@main @MainActor
struct Exercise {
  struct Reference: Decodable {
    let pad: UInt8
    let pixelsSHA256: String
    enum CodingKeys: String, CodingKey {
      case pad
      case pixelsSHA256 = "pixels_sha256"
    }
  }
  struct Route: Decodable { let frames: [Reference] }
  static func require(_ condition: Bool, _ reason: String) throws {
    if !condition {
      throw NSError(domain: "Pocket", code: 1, userInfo: [NSLocalizedDescriptionKey: reason])
    }
  }
  static func hash(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
  }
  static func settle(_ seconds: Double = 0.07) {
    RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
  }
  static func waitForDisplay(_ player: Player, _ reason: String, until ready: () -> Bool) throws {
    let deadline = Date(timeIntervalSinceNow: 2)
    while !ready() && Date() < deadline {
      player.refresh()
      settle(0.01)
    }
    try require(ready(), reason)
  }
  static func controls(_ view: NSView) -> [KeyButton] {
    if let button = view as? KeyButton { return [button] }
    return view.subviews.flatMap(controls)
  }
  static func snapshot(_ window: NSWindow, width: CGFloat, to url: URL) throws {
    window.setContentSize(NSSize(width: width, height: width * 1.7))
    settle()
    guard let view = window.contentView else { throw CocoaError(.fileNoSuchFile) }
    view.layoutSubtreeIfNeeded()
    let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
    view.cacheDisplay(in: view.bounds, to: bitmap)
    try bitmap.representation(using: .png, properties: [:])!.write(to: url)
    try require(abs(view.bounds.width - width) < 1, "resize failed")
    let scale = CGFloat(bitmap.pixelsWide) / width
    let layout = LCDLayout(enclosure: view.bounds.size, scale: scale)
    let zoom = Int(layout.size.width * scale / 160)
    let x0 = Int(layout.origin.x * scale)
    let y0 = Int((layout.origin.y + layout.faceOffset) * scale)
    let bezelTop = 20 * width / 400 + layout.faceOffset
    for kind in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] {
      guard let button = window.standardWindowButton(kind) else {
        throw CocoaError(.fileNoSuchFile)
      }
      let rect = button.convert(button.bounds, to: nil)
      let bottom = view.convert(view.bounds, to: nil).maxY - rect.minY
      try require(bezelTop - bottom >= 6, "Window control overlaps the display bezel")
    }
    guard let pixels = bitmap.bitmapData, bitmap.bitsPerPixel == 32 else {
      throw CocoaError(.fileReadCorruptFile)
    }
    // A nearest-neighbor LCD has a solid square for each source pixel.
    for y in 0..<(144 * zoom) {
      for x in 0..<(160 * zoom) {
        let offset = (y0 + y) * bitmap.bytesPerRow + (x0 + x) * 4
        let reference = offset - (y % zoom) * bitmap.bytesPerRow - (x % zoom) * 4
        if memcmp(pixels + offset, pixels + reference, 4) != 0 {
          throw NSError(
            domain: "Pocket", code: 1,
            userInfo: [
              NSLocalizedDescriptionKey: "Interpolated LCD at \(x),\(y) at \(zoom)x."
            ])
        }
      }
    }
  }
  static func key(_ window: NSWindow, code: UInt16, down: Bool, character: String) {
    let event = NSEvent.keyEvent(
      with: down ? .keyDown : .keyUp, location: .zero, modifierFlags: [],
      timestamp: 0, windowNumber: window.windowNumber, context: nil, characters: character,
      charactersIgnoringModifiers: character, isARepeat: false, keyCode: code)!
    window.sendEvent(event)
  }
  // Render the first four seconds of an audible cartridge with the Mac mixer.
  // This path needs neither a window nor access to a hardware output device.
  static func renderAudio(rom: URL, destination: URL) throws {
    let game = try Game(rom: rom, historySeconds: 0, sharing: false)
    try require(PocketAudio.mixerAvailable, "Mac audio component registry unavailable")
    let engine = AVAudioEngine()
    let node = AVAudioPlayerNode()
    let rate = Double(rp_audio_hz())
    guard let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 2),
      let output = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 4096)
    else { throw CocoaError(.fileReadCorruptFile) }
    try require(!FileManager.default.fileExists(atPath: destination.path), "output already exists")
    try PocketAudio.connect(node, to: engine, format: format)
    try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 4096)
    try engine.start()
    defer { engine.stop() }
    let file = try AVAudioFile(forWriting: destination, settings: [
      AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: rate, AVNumberOfChannelsKey: 2,
      AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false,
    ])
    var peak: Float = 0
    for step in 0..<240 {
      try game.step()
      guard let source = try PocketAudio.buffer(game.audio()) else {
        throw CocoaError(.fileReadCorruptFile)
      }
      node.scheduleBuffer(source)
      if step == 0 { try PocketAudio.play(node) }
      let status = try engine.renderOffline(source.frameLength, to: output)
      try require(status == .success && source.frameLength == output.frameLength, "incomplete mix")
      for channel in 0..<2 {
        let samples = output.floatChannelData![channel]
        for i in 0..<Int(output.frameLength) { peak = max(peak, abs(samples[i])) }
      }
      try file.write(from: output)
    }
    try require(peak > 0.001 && peak <= 1, "silent or clipped cartridge audio")
    print("Mac mixer rendered \(file.length) stereo frames at \(Int(rate)) Hz, peak \(peak).")
  }

  static func battery(at root: URL) throws {
    let files = FileManager.default
    try files.createDirectory(at: root, withIntermediateDirectories: false)
    defer { try? files.removeItem(at: root) }
    var rom = [UInt8](repeating: 0, count: 512 * 1024)
    rom.replaceSubrange(0x100..<0x103, with: [0xc3, 0x50, 1])
    rom[0x143] = 0xc0
    rom.replaceSubrange(0x147..<0x14a, with: [0x1b, 4, 2])
    let code: [UInt8] = [
      0x3e, 0x0a, 0xea, 0, 0, // Enable.
      0xfa, 0, 0xa0, 0x3c, 0xea, 0, 0xa0, // Increment the initial byte.
      0xaf, 0xea, 0, 0, // Disable and commit.
      0x18, 0xfe,
    ]
    rom.replaceSubrange(0x150..<(0x150 + code.count), with: code)
    rom[0x14d] = rom[0x134...0x14c].reduce(UInt8(0)) { $0 &- $1 &- 1 }
    let sum = rom.reduce(UInt16(0)) { $0 &+ UInt16($1) }
    rom[0x14e] = UInt8(sum >> 8)
    rom[0x14f] = UInt8(truncatingIfNeeded: sum)
    let bytes = Data(rom)
    let image = root.appendingPathComponent("battery.gbc")
    try bytes.write(to: image)
    let live = root.appendingPathComponent("RGB Pocket Saves/\(hash(bytes))/battery.sav")
    let copyA = root.appendingPathComponent("initial.sav")
    let copyB = root.appendingPathComponent("other.sav")
    let bundle = root.appendingPathComponent("replay")
    let player = Player(saveRoot: root)
    defer {
      player.close()
      Game.owner.sync {}
    }
    try player.open(image, running: false)
    var ignored: RPGame = 0
    let badStart = rp_open_persistent(
      image.path, nil, nil, 10, root.path, player.game!.id, 2, &ignored)
    try require(badStart == RP_ARGUMENT && ignored == 0, "failed startup took the save writer")
    do {
      _ = try Game(rom: image, historySeconds: 0, sharing: false, saveRoot: root)
      try require(false, "second window acquired the save writer")
    } catch let error as PocketError where error.code == RP_SAVE_BUSY {}
    try player.game!.step()
    try require(player.close(), "initial close failed")
    Game.owner.sync {}
    let prior = try Data(contentsOf: live)
    try require(prior[40] == 0, "close lost the completed transaction")
    try files.copyItem(at: live, to: copyA)

    try player.open(image, running: false)
    try player.game!.step()
    try player.game!.exportReplay(to: bundle, frames: [1])
    let safe = root.appendingPathComponent("backed-up.sav")
    try files.moveItem(at: live, to: safe)
    try Data("damaged".utf8).write(to: live)
    try require(!player.close() && player.game != nil && player.saveFailed, "close discarded a failed save")
    try require(try Data(contentsOf: live) == Data("damaged".utf8), "damaged file was overwritten")
    try files.removeItem(at: live)
    try files.moveItem(at: safe, to: live)
    player.retrySave()
    try waitForDisplay(player, "retry failed") { !player.saveFailed }
    try files.copyItem(at: live, to: copyB)
    let newer = try Data(contentsOf: copyB)
    try require(newer[40] == 1, "reopen lost initial progress")
    do {
      try player.replay(bundle, paced: false)
      try require(false, "missing replay copy was accepted")
    } catch let error as PocketError where error.code == RP_INITIAL_SAVE {}
    do {
      try player.replay(bundle, initialSave: copyB, paced: false)
      try require(false, "wrong replay copy was accepted")
    } catch let error as PocketError where error.code == RP_REPLAY {}
    do {
      try player.replay(bundle, initialSave: live, paced: false)
      try require(false, "writable file was accepted as a replay copy")
    } catch let error as PocketError where error.code == RP_SAVE_INVALID {}
    let replay = try Game(replaying: player.game!, bundle: bundle, initialSave: copyA, paced: false)
    var status = try replay.status()
    let deadline = Date(timeIntervalSinceNow: 2)
    while status.running != 0 && Date() < deadline {
      settle(0.01)
      status = try replay.status()
    }
    try require(status.running == 0 && status.frame == 1, "private-copy replay did not verify")
    try require(try Data(contentsOf: copyA) == prior, "replay modified its initial copy")
    try require(try Data(contentsOf: live) == newer, "replay modified the live save")

    let invalid = root.appendingPathComponent("invalid.gbc")
    try Data([0]).write(to: invalid)
    try player.game!.grant()
    do {
      try player.open(invalid, running: false)
      try require(false, "replacement interrupted remote control")
    } catch let error as PocketError where error.code == RP_BUSY {}
    try require(try player.game!.status().manual == 0, "replacement revoked remote control")
    try player.game!.reclaim()
    try player.game!.run(true)
    do {
      try player.open(invalid, running: false)
      try require(false, "invalid replacement was accepted")
    } catch let error as PocketError where error.code == RP_ROM {}
    try require(try player.game?.status().running == 1, "failed replacement stopped local play")
    try player.game!.run(false)
    try player.open(image, running: false)
    try player.game!.step()
    try require(player.close(), "replacement close failed")
    Game.owner.sync {}
    try require(try Data(contentsOf: live)[40] == 2, "same-image replacement lost progress")
    print("Mac battery ownership, replacement, retry, and private replay passed.")
  }

  static func main() throws {
    let args = CommandLine.arguments
    if args.count == 3 && args[1] == "battery" {
      try battery(at: URL(fileURLWithPath: args[2]))
      return
    }
    if args.count == 4 && args[1] == "audio" {
      try renderAudio(rom: URL(fileURLWithPath: args[2]), destination: URL(fileURLWithPath: args[3]))
      return
    }
    // Isolate this process from the player's saved history preference.
    UserDefaults.standard.setVolatileDomain(
      ["historySeconds": args[1] == "latest" ? 0 : 10], forName: UserDefaults.argumentDomain)
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    app.finishLaunching()
    // The save owner rejects symlink components, including macOS's /var alias.
    let privateRoot = URL(fileURLWithPath: "/private/tmp").appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(
      at: privateRoot, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    defer { try? FileManager.default.removeItem(at: privateRoot) }
    let delegate = AppDelegate(player: Player(saveRoot: privateRoot))
    delegate.showWindow()
    let player = delegate.player
    let window = delegate.window!
    defer {
      window.close()
      Game.owner.sync {}
    }
    let rom = URL(fileURLWithPath: args[2])
    let out = URL(fileURLWithPath: args[3])
    try player.open(rom, running: false)
    let game = player.game!
    if args[1] == "arcade" {
      try require(game.hasSave, "arcade requires the save profile")
      player.muted = true
      for _ in 0..<6 { try game.step() }
      player.refresh()
      settle()
      let menu = try game.picture().1
      try snapshot(window, width: 400, to: out.appendingPathComponent("arcade-menu.png"))
      player.togglePause()
      try waitForDisplay(player, "game did not start") { player.manual && player.running }
      window.makeFirstResponder(nil)
      func press(_ code: UInt16, _ down: Bool, _ mask: UInt8) throws {
        key(window, code: code, down: down, character: code == 49 ? " " : code == 36 ? "\r" : "")
        try waitForDisplay(player, "keyboard mask \(mask)") { player.effective == mask }
        settle(0.07)
      }
      try press(36, true, 128)
      try press(36, false, 0)
      try waitForDisplay(player, "still on menu") { (try? game.picture().1) != menu }
      try snapshot(window, width: 400, to: out.appendingPathComponent("arcade-game.png"))
      try press(49, true, 64)
      try press(36, true, 192)
      let first = player.frame
      try waitForDisplay(player, "hold timed out") { player.frame >= first + 32 }
      try press(49, false, 128)
      try press(36, false, 0)
      try waitForDisplay(player, "shortcut did not return") { (try? game.picture().1) == menu }
      try require(player.close(), "arcade close")
      try player.open(rom, running: false)
      for _ in 0..<6 { try player.game!.step() }
      try require(try player.game!.picture().1 == menu, "reopen did not restore the menu")
      print("Mac keyboard launch, staggered return, menu pixels and reopen verified.")
      return
    }
    if args[1] == "color" {
      let samples = try JSONDecoder().decode(
        [String].self, from: Data(contentsOf: URL(fileURLWithPath: args[4])))
      try require(samples.count == 14, "missing color samples")
      for (index, expected) in samples.enumerated() {
        try game.set((7...9).contains(index) ? 1 : 0)
        try game.step()
        player.refresh()
        try require(try hash(game.picture().1) == expected, "color mismatch at frame \(index+1)")
      }
      let deadline = Date(timeIntervalSinceNow: 2)
      while player.frame < 14 && Date() < deadline {
        settle(0.01)
        player.refresh()
      }
      try require(player.image != nil && player.frame == 14, "no final color picture")
      try snapshot(window, width: 400, to: out.appendingPathComponent("color-400.png"))
      print("Console verified 14 color frames.")
      return
    }
    if args[1] == "check-report" {
      let replay = try Game(replaying: game, bundle: out, paced: false)
      let destination = URL(fileURLWithPath: args[4])
      var frame: UInt64 = 1
      try require(rp_export_replay(replay.id, destination.path, &frame, 1) == RP_BUSY,
                  "re-exported an imported recording")
      var status = RPStatus()
      let deadline = Date(timeIntervalSinceNow: 5)
      var code: Int32
      repeat {
        settle(0.01)
        code = rp_status(replay.id, &status)
      } while status.running != 0 && Date() < deadline
      try require(status.running == 0, "replay timed out")
      if code == RP_OK {
        try require(rp_save_difference(replay.id, destination.path) == RP_NOT_READY,
                    "unexpected report for a successful replay")
        try require(!FileManager.default.fileExists(atPath: destination.path), "spurious report")
      } else {
        try require(code == RP_REPLAY && status.frame == 5, "wrong failing checkpoint")
        try require(rp_save_difference(replay.id, destination.path) == RP_OK, "report save failed")
        let original = try Data(contentsOf: destination)
        try require(rp_save_difference(replay.id, destination.path) == RP_FILE, "overwrite accepted")
        try require(try Data(contentsOf: destination) == original, "report changed")
      }
      return
    }
    if args[1] == "replay" {
      for _ in 0..<12 {
        let transient = try Game(replaying: game, bundle: out, paced: true)
        try require(try transient.status().replay != 0, "missing replay worker")
      }
      Game.owner.sync {}
      var failure: String?
      let errors = player.$message.compactMap { $0 }.sink { failure = $0 }
      defer { errors.cancel() }
      try player.replay(out, paced: false)
      let deadline = Date(timeIntervalSinceNow: 90)
      while player.running && Date() < deadline {
        settle(0.01)
        player.refresh()
      }
      if let failure {
        FileHandle.standardError.write(Data((failure + "\n").utf8))
        window.close()
        Game.owner.sync {}
        exit(1)
      }
      try require(
        player.replaying && !player.running && player.frame > 0 && player.message == nil,
        player.message ?? "replay did not finish")
      print("Console verified replay through frame \(player.frame).")
      return
    }
    if args[1] == "latest" {
      for _ in 1...3 { try game.step() }
      print(game.directory!.path)
      fflush(stdout)
      try require(readLine() == "quit", "unexpected latest-frame command")
      return
    }
    if args[1] == "attach" {
      try game.step()
      player.grant()
      settle()
      var frame: UInt64 = 1
      let export = out.appendingPathComponent("export")
      try require(rp_export_replay(game.id, export.path, &frame, 1) == RP_BUSY,
                  "export allowed during automation")
      print(game.directory!.path)
      fflush(stdout)
      while let command = readLine() {
        if command == "quit" { return }
        if command == "reclaim" {
          player.reclaim()
          settle()
        }
        if command == "grant" {
          player.grant()
          settle()
        }
        if command == "export" {
          try waitForDisplay(player, "export did not become available") { player.canExport }
          let bounds = try game.exportBounds()
          let frames = AppDelegate.checkpoints("15, 16, 53", within: bounds)
          try require(frames != nil, "selected frames missing")
          let paused = try game.status()
          var message: String?
          let result = player.$message.compactMap { $0 }.sink { message = $0 }
          defer { result.cancel() }
          player.exportReplay(to: export, frames: frames!)
          try waitForDisplay(player, "export did not finish") { message != nil && player.canExport }
          try require(message?.contains(export.path) == true, message ?? "missing export location")
          let after = try game.status()
          try require(after.frame == paused.frame && after.cycle == paused.cycle && after.running == 0,
                      "export changed the paused game")
        }
        player.refresh()
        settle()
        print("\(player.frame) \(player.effective) \(player.manual) \(player.running)")
        fflush(stdout)
      }
      return
    }
    let route = try JSONDecoder().decode(
      Route.self, from: Data(contentsOf: URL(fileURLWithPath: args[4])))
    try require(route.frames.count == 66, "missing Lantern route")
    for _ in 0..<4 { try game.step() }
    for (i, item) in route.frames.enumerated() {
      try game.set(item.pad)
      try game.step()
      player.refresh()
      try require(try hash(game.picture().1) == item.pixelsSHA256, "Lantern mismatch at \(i)")
    }
    settle()
    try require(player.image != nil && player.frame == 70, "no lit picture")
    try snapshot(window, width: 300, to: out.appendingPathComponent("lantern-300.png"))
    try snapshot(window, width: 400, to: out.appendingPathComponent("lantern-400.png"))
    try snapshot(window, width: 500, to: out.appendingPathComponent("lantern-500.png"))
    let keys = controls(window.contentView!)
    let labels = keys.filter { $0.accessibilityRole() == .button }.compactMap {
      $0.accessibilityLabel()
    }
    print("Accessible controls", labels)
    fflush(stdout)
    try require(
      Set(ButtonID.allCases.map(\.label)).isSubset(of: labels), "missing accessibility labels")
    player.togglePause()
    try waitForDisplay(player, "game did not resume") { player.manual && player.running }
    window.makeFirstResponder(nil)
    let bindings: [(UInt16, String)] = [
      (124, ""), (123, ""), (126, ""), (125, ""), (7, "x"), (6, "z"), (49, " "), (36, "\r"),
    ]
    for (index, binding) in bindings.enumerated() {
      key(window, code: binding.0, down: true, character: binding.1)
      try waitForDisplay(player, "key down \(index)") { player.effective == 1 << index }
      key(window, code: binding.0, down: false, character: binding.1)
      try waitForDisplay(player, "key up \(index)") { player.effective == 0 }
    }
    for button in keys {
      try require(button.accessibilityPerformPress(), "disabled accessibility button")
      settle(0.055)
      try require(try game.status().buttons == button.keyID.mask, "accessibility action failed")
      settle(0.11)
      try require(try game.status().buttons == 0, "accessibility key stuck")
    }
    let focused = keys.first { $0.keyID == .a }!
    try require(window.makeFirstResponder(focused), "A button could not take keyboard focus")
    key(window, code: 49, down: true, character: " ")
    key(window, code: 49, down: false, character: " ")
    settle(0.055)
    try require(try game.status().buttons == 16, "Space did not activate focused A")
    window.makeFirstResponder(nil)
    settle(0.11)
    player.input(.left, down: true)
    player.input(.a, down: true, key: true)
    settle()
    try require(try game.status().buttons == 18, "combined input")
    delegate.windowDidResignKey(Notification(name: NSWindow.didResignKeyNotification))
    settle()
    try require(try game.status().buttons == 0, "focus did not clear")
    let startKey = keys.first { $0.keyID == .start }!
    let location = startKey.convert(
      NSPoint(x: startKey.bounds.midX, y: startKey.bounds.midY), to: nil)
    window.sendEvent(
      NSEvent.mouseEvent(
        with: .leftMouseDown, location: location,
        modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber, context: nil,
        eventNumber: 1, clickCount: 1, pressure: 1)!)
    settle()
    try require(try game.status().buttons == 128, "pointer press failed")
    window.sendEvent(
      NSEvent.mouseEvent(
        with: .leftMouseUp, location: NSPoint(x: -10, y: -10),
        modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber, context: nil,
        eventNumber: 1, clickCount: 1, pressure: 0)!)
    settle()
    try require(try game.status().buttons == 0, "pointer release outside")
    let bad = out.appendingPathComponent("invalid.gb")
    try Data([1, 2, 3]).write(to: bad)
    do {
      try player.open(bad)
      throw CocoaError(.fileReadUnknown)
    } catch is PocketError {}
    try FileManager.default.removeItem(at: bad)
    try require(player.game === game && player.running, "invalid cartridge replaced active game")
    player.grant()
    settle()
    try require(!player.manual && !player.running && player.effective == 0, "unsafe handoff")
    player.reclaim()
    settle()
    try require(player.manual && !player.running, "bad reclaim")
    print(
      "Verified 66 Lantern pictures, 8 keys, focus loss, outside release, rejected replacement and handoff."
    )
  }
}
