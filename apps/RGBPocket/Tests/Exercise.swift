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

  static func main() throws {
    let args = CommandLine.arguments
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
    let delegate = AppDelegate()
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
