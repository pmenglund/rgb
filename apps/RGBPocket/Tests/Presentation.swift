// Native presentation benchmark. Compile this entry point with the app
// sources and -D POCKET_EXERCISE, using one Rust archive for both builds.
import AppKit
import CryptoKit
import SwiftUI

@main @MainActor
struct Presentation {
  static func usage() -> (Double, Int) {
    var r = rusage()
    precondition(getrusage(RUSAGE_SELF, &r) == 0)
    let cpu =
      Double(r.ru_utime.tv_sec + r.ru_stime.tv_sec)
      + Double(r.ru_utime.tv_usec + r.ru_stime.tv_usec) / 1_000_000
    return (cpu, Int(r.ru_maxrss))
  }

  static func main() throws {
    let args = CommandLine.arguments
    guard args.count == 6, let warmup = Int(args[3]), let count = Int(args[4]) else {
      fatalError("Usage: Presentation ROM BUTTONS WARMUP FRAMES LABEL")
    }
    let rom = URL(fileURLWithPath: args[1])
    let masks = try Data(contentsOf: URL(fileURLWithPath: args[2]))
    precondition(count > 0 && warmup > 0 && masks.count >= warmup + count)
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    app.finishLaunching()
    // Never make this window key or intercept the player's input.
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 400, height: 680), styleMask: [.borderless],
      backing: .buffered, defer: false)
    window.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.desktopWindow)))
    window.ignoresMouseEvents = true
    window.isReleasedWhenClosed = false
    let prefs = UserDefaults(suiteName: "RGBPocketBenchmark." + UUID().uuidString)!
    prefs.setVolatileDomain(["historySeconds": 10], forName: UserDefaults.argumentDomain)
    let player = Player(preferences: prefs)
    window.contentView = NSHostingView(rootView: Handheld(player: player).ignoresSafeArea())
    window.orderBack(nil)
    defer {
      player.close()
      window.close()
      Game.owner.sync {}
    }
    try player.open(rom, running: false)
    let game = player.game!
    var mask: UInt8 = 0
    func advance(_ tick: Int) throws {
      if mask != masks[tick] {
        mask = masks[tick]
        try game.set(mask)
      }
      try game.step()
    }
    func present(_ tick: Int) {
      let deadline = Date(timeIntervalSinceNow: 2)
      player.refresh()
      while player.frame < UInt64(tick + 1) && Date() < deadline {
        _ = RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.0005))
      }
      precondition(player.frame == UInt64(tick + 1) && player.effective == mask)
      window.displayIfNeeded()
    }
    for i in 0..<warmup { try advance(i) }
    present(warmup - 1)
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.2))
    var previous = player.image!
    var created = 0
    var digest = SHA256()
    let start = usage()
    let clock = ProcessInfo.processInfo.systemUptime
    for i in 0..<count {
      try autoreleasepool {
        try advance(warmup + i)
        present(warmup + i)
        let image = player.image!
        if previous !== image { created += 1 }
        previous = image
        digest.update(data: image.dataProvider!.data! as Data)
        let until = clock + Double(i + 1) / 60 - ProcessInfo.processInfo.systemUptime
        if until > 0 { RunLoop.main.run(until: Date(timeIntervalSinceNow: until)) }
      }
    }
    let elapsed = ProcessInfo.processInfo.systemUptime - clock
    let (cpu, rss) = usage()
    let row: [String: Any] = [
      "label": args[5], "warmup": warmup, "frames": count, "created": created,
      "elapsed_s": elapsed, "cpu_s": cpu - start.0, "peak_bytes": rss,
      "rgb_sha256": digest.finalize().map { String(format: "%02x", $0) }.joined(),
    ]
    print(
      String(
        decoding: try JSONSerialization.data(withJSONObject: row, options: .sortedKeys),
        as: UTF8.self))
  }
}
