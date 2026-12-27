// SPDX-License-Identifier: MIT
// Two disposable app bundles run the shared handoff code in a separate namespace.
import AppKit

@main @MainActor final class PairCheck: NSObject, NSApplicationDelegate {
  private var seen = Set<String>()
  let directory = Bundle.main.bundleURL.deletingLastPathComponent()
  static func main() {
    let delegate = PairCheck()
    NSApplication.shared.delegate = delegate
    withExtendedLifetime(delegate) { NSApp.run() }
  }
  func mark(_ value: String) {
    try? Data(value.utf8).write(
      to: directory.appendingPathComponent("test-state"), options: .atomic)
  }
  func applicationDidFinishLaunching(_ note: Notification) {
    DispatchQueue.main.asyncAfter(deadline: .now() + 25) { exit(2) }
    if Bundle.main.bundleIdentifier == Handoff.namespace + ".studio" {
      DistributedNotificationCenter.default().addObserver(
        self, selector: #selector(consume(_:)), name: Handoff.event, object: nil)
      mark("ready")
    } else {
      Task {
        do {
          try await send()
          print("Verified two-process handoff, consumed and expired receipts, and paused frame 16.")
          exit(0)
        } catch {
          print(
            "Handoff failed", error.localizedDescription,
            (try? String(
              contentsOf: directory.appendingPathComponent("test-state"), encoding: .utf8))
              ?? "no receiver")
          exit(1)
        }
      }
    }
  }

  @objc func consume(_ note: Notification) {
    do {
      guard let nonce = note.object as? String, UUID(uuidString: nonce) != nil,
        seen.insert(nonce).inserted
      else { return }
      mark("received")
      // The receiving app itself is not an authorized sender. This attempt
      // must leave the original receipt available to the pinned Pocket peer.
      var foreign = note
      foreign.userInfo?["sender"] = getpid()
      try ensureStudio((try? Handoff.receive(foreign)) == nil)
      let packet: Handoff?
      do { packet = try Handoff.receive(note) } catch {
        mark((error as? StudioError)?.message ?? "receipt rejected")
        packet = nil
      }
      if let packet {
        mark("verified")
        let wrongID = UUID()
        let other = Handoff(
          nonce: wrongID, created: Date(), capture: packet.capture,
          selection: packet.selection, revision: packet.revision, symbol: packet.symbol)
        let file = try PrivateFiles.folder("Handoffs").appendingPathComponent(wrongID.uuidString)
        try PrivateFiles.write(JSONEncoder().encode(other), at: file)
        defer { try? FileManager.default.removeItem(at: file) }
        var corrupt = note
        corrupt.object = wrongID.uuidString
        corrupt.userInfo?["digest"] = String(repeating: "0", count: 64)
        try ensureStudio(
          (try? Handoff.receive(corrupt)) == nil
            && !FileManager.default.fileExists(atPath: file.path))
        let map = try BuildMap(authorized: directory, for: packet.capture.state)
        guard let door = map.targets.first(where: { $0.id == packet.selection }),
          let link = door.links.first(where: { $0.symbol == packet.symbol })
        else { exit(3) }
        let excerpt = try map.excerpt(link)
        try ensureStudio(
          packet.revision == map.receipt.revision && packet.capture.state.frame == 16
            && packet.capture.state.field("door.open")?.value == 1
            && excerpt.contains("let count = 2;")
            && (try? Handoff.receive(note)) == nil)
      }
      let receipt = directory.appendingPathComponent(nonce)
      let claimed = PrivateFiles.base.appendingPathComponent("Handoffs/" + nonce)
      try ensureStudio(!FileManager.default.fileExists(atPath: claimed.path))
      try PrivateFiles.write(Data((packet?.capture.rgb.fingerprint ?? "expired").utf8), at: receipt)
      if packet == nil { exit(0) }
    } catch {
      mark("processing failed: " + error.localizedDescription)
      exit(4)
    }
  }

  func send() async throws {
    var game: UInt64 = 0
    try ensureStudio(
      rp_open(directory.path + "/game.gb", directory.path + "/game.inspect.json", nil, &game) == 0)
    defer { _ = rp_close(game) }
    for n in 1...16 {
      let key: UInt8 = (6...10).contains(n) ? 1 : n >= 14 ? 8 : 0
      try ensureStudio(rp_input(game, key) == 0 && rp_step(game) == 0)
    }
    var pixels = [UInt8](repeating: 0, count: 160 * 144 * 3)
    var json = [UInt8](repeating: 0, count: 65536)
    var count = 0
    try ensureStudio(rp_observe(game, 16, &pixels, pixels.count, &json, json.count, &count) == 0)
    let state = try JSONDecoder().decode(Observation.self, from: Data(json.prefix(count)))
    let capture = Capture(state: state, rgb: Data(pixels))
    let map = try BuildMap(authorized: directory, for: state)
    for expired in [false, true] {
      let id = UUID()
      let packet = Handoff(
        nonce: id, created: Date(timeIntervalSinceNow: expired ? -120 : 0), capture: capture,
        selection: "door", revision: map.receipt.revision, symbol: "Display write")
      let receipt = directory.appendingPathComponent(id.uuidString)
      defer {
        try? FileManager.default.removeItem(
          at: PrivateFiles.base.appendingPathComponent("Handoffs/" + id.uuidString))
      }
      try await packet.open()
      for _ in 0..<100 where !FileManager.default.fileExists(atPath: receipt.path) {
        try await Task.sleep(nanoseconds: 100_000_000)
      }
      if !FileManager.default.fileExists(atPath: receipt.path) {
        print(
          "Expected expiration", expired,
          (try? String(contentsOf: directory.appendingPathComponent("test-state"), encoding: .utf8))
            ?? "no receiver")
      }
      let outcome = try String(contentsOf: receipt, encoding: .utf8)
      try ensureStudio(outcome == (expired ? "expired" : capture.rgb.fingerprint))
    }
    var status = RPStatus()
    try ensureStudio(
      rp_status(game, &status) == 0 && status.running == 0 && status.frame == 16
        && status.cycle == state.cycle)
  }
}
