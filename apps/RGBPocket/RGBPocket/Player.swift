import AppKit
import SwiftUI

enum ButtonID: Int, CaseIterable {
  case right, left, up, down, a, b, select, start
  var mask: UInt8 { 1 << rawValue }
  var label: String { ["Right", "Left", "Up", "Down", "A", "B", "Select", "Start"][rawValue] }
  var key: String { ["→", "←", "↑", "↓", "X", "Z", "Space", "Return"][rawValue] }
  static func mapped(_ event: NSEvent) -> Self? {
    switch event.keyCode {
    case 124: return .right
    case 123: return .left
    case 126: return .up
    case 125: return .down
    case 36, 76: return .start
    case 49: return .select
    default:
      switch event.charactersIgnoringModifiers?.lowercased() {
      case "x": return .a
      case "z": return .b
      default: return nil
      }
    }
  }
}

struct PocketError: LocalizedError {
  let code: Int32
  var errorDescription: String? {
    switch Int(code) {
    case RP_FILE:
      return "Couldn’t read the cartridge or create a private session. Check file access."
    case RP_ROM: return "Unsupported cartridge. Open a valid Game Boy or Game Boy Color ROM with a supported mapper."
    case RP_BUSY: return "Reclaim control before playing or replacing the cartridge."
    case RP_REPLAY:
      return "The replay is invalid or belongs to another cartridge, descriptor, engine build or initial save."
    case RP_SAVE_BUSY:
      return "This cartridge’s battery save is open in another window. Close that cartridge and try again."
    case RP_SAVE_INVALID:
      return "Pocket couldn’t read a valid private battery save. Check its identity, permissions and file type, then try again."
    case RP_SAVE_WRITE:
      return "Pocket couldn’t update the battery save. Check file access and disk space, then choose Game → Retry Battery Save."
    case RP_INITIAL_SAVE:
      return "This recording needs a separate private copy of its initial battery save."
    case RP_FAULT: return "The emulator stopped. Check the cartridge and reopen it."
    default: return "Pocket couldn’t complete this action (\(code))."
    }
  }
}

final class Game: @unchecked Sendable {
  static let owner = DispatchQueue(label: "org.rgb.pocket.owner", qos: .userInteractive)
  static let saveQueue = DispatchQueue(label: "org.rgb.pocket.saves", qos: .utility)
  let id: RPGame
  let hasSave: Bool
  let directory: URL?
  private(set) var studioBuild:URL?
  private static func check(_ code: Int32) throws {
    if code != 0 { throw PocketError(code: code) }
  }

  init(
    rom: URL, historySeconds: UInt32, sharing: Bool = true, saveRoot: URL? = nil,
    replacing previous: Game? = nil, running: Bool = false
  ) throws {
    let sibling = rom.deletingPathExtension().appendingPathExtension("inspect.json")
    let descriptor = FileManager.default.fileExists(atPath: sibling.path) ? sibling.path : nil
    let directory = sharing ? URL(fileURLWithPath: "/tmp/rgb-\(UUID().uuidString)") : nil
    var token: RPGame = 0
    try Self.check(
      rp_open_persistent(
        rom.path, descriptor, directory?.path, historySeconds, saveRoot?.path, previous?.id ?? 0,
        running ? 1 : 0, &token))
    self.id = token
    hasSave = rp_has_save(token) != 0
    self.directory = directory
    let launch=rom.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    if launch.deletingLastPathComponent().path==PrivateFiles.base.appendingPathComponent("Runs").path,
       let ticket=UUID(uuidString:launch.lastPathComponent) {
      studioBuild=PrivateFiles.base.appendingPathComponent("Live/"+ticket.uuidString)
    }
  }
  init(replaying source: Game, bundle: URL, initialSave: URL? = nil, paced: Bool) throws {
    var token: RPGame = 0
    try Self.check(
      rp_replay_with_save(source.id, bundle.path, initialSave?.path, paced ? 1 : 0, &token))
    id = token
    hasSave = false
    directory = nil
  }
  deinit {
    let token = id
    Self.owner.async { rp_close(token) }
  }
  func close() throws { try Self.check(rp_close(id)) }
  func prepareSaveClose(replacing: Bool) throws {
    try Self.check(rp_prepare_save_close(id, replacing ? 1 : 0))
  }
  func flushSave() throws { try Self.check(rp_flush_save(id)) }

  struct Display {
    let status: RPStatus
    let picture: (UInt64, Data)?
    let samples: [Int16]
  }
  func display(after frame: UInt64) throws -> Display {
    let state = try status()
    return try Display(
      status: state, picture: state.frame > 0 && state.frame != frame ? picture() : nil,
      samples: (state.running != 0 || state.replay != 0) ? audio() : [])
  }
  func audio() throws -> [Int16] {
    var samples = [Int16](repeating: 0, count: 8192)
    var count = 0
    try samples.withUnsafeMutableBufferPointer {
      try Self.check(rp_drain_audio(id, $0.baseAddress, $0.count, &count))
    }
    samples.removeLast(samples.count - count)
    return samples
  }
  func status() throws -> RPStatus {
    var s = RPStatus()
    let result = rp_status(id, &s)
    // A stopped CPU still has a readable status and may have a final picture.
    if result == RP_FAULT && s.faulted != 0 { return s }
    if result == RP_REPLAY {
      throw NSError(
        domain: "RGBPocket", code: Int(result),
        userInfo: [
          NSLocalizedDescriptionKey: replayFailure(frame: s.frame)
        ])
    }
    try Self.check(result)
    return s
  }
  private func replayFailure(frame: UInt64) -> String {
    let message = "Replay verification failed at frame \(frame)."
    let files = FileManager.default
    let root: URL
    if let path = ProcessInfo.processInfo.environment["RGB_POCKET_EVIDENCE"], !path.isEmpty {
      root = URL(fileURLWithPath: path, isDirectory: true)
    } else {
      root = files.homeDirectoryForCurrentUser.appendingPathComponent(
        "Library/Application Support/RGB Pocket/Replays", isDirectory: true)
    }
    let report = root.appendingPathComponent("divergence-\(UUID().uuidString).json")
    let failed = "\(message) Couldn’t save the comparison. Check file access and disk space."
    do {
      try files.createDirectory(
        at: root, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    } catch { return failed }
    switch Int(rp_save_difference(id, report.path)) {
    case RP_OK: return "\(message) Comparison saved to \(report.path)"
    case RP_NOT_READY: return message
    default: return failed
    }
  }
  func picture() throws -> (UInt64, Data) {
    var handle: RPImage = 0
    try Self.check(rp_capture(id, &handle))
    defer { rp_release(handle) }
    var frame: UInt64 = 0
    var bytes = Data(count: Int(RP_RGB_BYTES))
    try bytes.withUnsafeMutableBytes { raw in
      try Self.check(rp_copy(handle, raw.bindMemory(to: UInt8.self).baseAddress, raw.count, &frame))
    }
    return (frame, bytes)
  }
  func exportBounds() throws -> ClosedRange<UInt64> {
    var first: UInt64 = 0
    var last: UInt64 = 0
    try Self.check(rp_export_bounds(id, &first, &last))
    return first...last
  }
  func exportReplay(to directory: URL, frames: [UInt64]) throws {
    let code = frames.withUnsafeBufferPointer {
      rp_export_replay(id, directory.path, $0.baseAddress, $0.count)
    }
    try Self.check(code)
  }
  func set(_ mask: UInt8) throws { try Self.check(rp_input(id, mask)) }
  func run(_ active: Bool) throws { try Self.check(rp_run(id, active ? 1 : 0)) }
  func step() throws { try Self.check(rp_step(id)) }
  func grant() throws { try Self.check(rp_grant(id)) }
  func reclaim() throws { try Self.check(rp_reclaim(id)) }
}

// The LCD owns the only high-frequency publisher. A new video frame can
// have identical pixels, while its input, sound and inspection state change.
@MainActor
final class LCDPicture: ObservableObject {
  @Published private(set) var image: CGImage?
  private var pixels: Data?
  private let colorSpace = CGColorSpace(name: CGColorSpace.sRGB)!

  func display(_ data: Data) {
    guard data != pixels else { return }
    let provider = CGDataProvider(data: data as CFData)!
    let picture = CGImage(
      width: 160, height: 144, bitsPerComponent: 8, bitsPerPixel: 24,
      bytesPerRow: 480, space: colorSpace,
      bitmapInfo: CGBitmapInfo(rawValue: 0), provider: provider, decode: nil,
      shouldInterpolate: false, intent: .defaultIntent)
    pixels = data
    image = picture
  }

  func clear() {
    pixels = nil
    image = nil
  }
}

@MainActor
final class Player: ObservableObject {
  private let preferences: UserDefaults
  private let saveRoot: URL?
  private let audio = PocketAudio()
  var muted: Bool = false {
    didSet { if muted { audio.stop() } }
  }
  init(
    preferences: UserDefaults = .standard,
    saveRoot: URL? = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
  ) {
    self.preferences = preferences
    self.saveRoot = saveRoot
  }
  var historySeconds: UInt32 {
    get {
      guard let value = preferences.object(forKey: "historySeconds") as? Int,
        let seconds = UInt32(exactly: value), seconds <= rp_max_history_seconds()
      else { return 10 }
      return seconds
    }
    set {
      guard newValue <= rp_max_history_seconds() else { return }
      preferences.set(Int(newValue), forKey: "historySeconds")
    }
  }

  let lcd = LCDPicture()
  var image: CGImage? { lcd.image }
  @Published private(set) var effective: UInt8 = 0
  @Published private(set) var running = false
  @Published private(set) var faulted = false
  @Published private(set) var manual = false
  @Published private(set) var replaying = false
  @Published var message: String?
  @Published private(set) var saveFailed = false
  private var saving = false
  private var savePoll: UInt64 = 0
  private var lastSavePoll: UInt64 = 0
  var stateLabel: String {
    if game == nil { return "Ready" }
    if faulted { return "Stopped" }
    if replaying { return running ? "Replay" : "Replay complete" }
    if handoff { return "Please wait" }
    if !manual { return "Codex control" }
    return running ? "Playing" : "Paused"
  }
  @Published private(set) var game: Game?
  private(set) var frame: UInt64 = 0
  let inspector = PocketInspector()
  var inspectedGame: Game? { playback ?? game }
  private var playback: Game?
  private var keyboard: UInt8 = 0
  private var pointer: UInt8 = 0
  private var pulse: UInt8 = 0
  private var releases: [ButtonID: Task<Void, Never>] = [:]
  private var timer: Timer?
  private var generation: UInt64 = 0
  private var reading = false
  @Published private(set) var handoff = false

  func startDisplay() {
    guard timer == nil else { return }
    let timer = Timer(timeInterval: 1 / 60, repeats: true) { [weak self] _ in
      MainActor.assumeIsolated { self?.refresh() }
    }
    RunLoop.main.add(timer, forMode: .common)
    self.timer = timer
  }
  @discardableResult
  func close() -> Bool {
    do {
      if let game {
        cancelSavePoll()
        if game.hasSave { try game.prepareSaveClose(replacing: false) }
        Game.owner.sync {}
        try Game.saveQueue.sync { try game.close() }
      }
    } catch {
      saveFailed = true
      message = error.localizedDescription
      return false
    }
    timer?.invalidate()
    timer = nil
    clear()
    playback = nil
    game = nil
    resetDisplay()
    saveFailed = false
    saving = false
    return true
  }
  private func prepareSaveClose() throws {
    guard let game, game.hasSave else { return }
    cancelSavePoll()
    Game.owner.sync {}
    try game.prepareSaveClose(replacing: true)
    try Game.saveQueue.sync { try game.flushSave() }
  }
  private func resetDisplay() {
    audio.stop()
    generation &+= 1
    reading = false
    handoff = false
    lcd.clear()
    frame = 0
    faulted = false
    effective = 0
    running = false
    manual = false
    replaying = playback != nil
  }
  func open(_ url: URL, running: Bool = true) throws {
    let previous = game
    var wasRunning = false
    if let previous, previous.hasSave {
      guard !handoff && (manual || replaying) else { throw PocketError(code: Int32(RP_BUSY)) }
      let state = try previous.status()
      wasRunning = state.running != 0 && state.manual != 0
    }
    let candidate: Game
    do {
      try prepareSaveClose()
      candidate = try Game(
        rom: url, historySeconds: historySeconds, saveRoot: saveRoot, replacing: previous,
        running: running)
    } catch {
      if let failure = error as? PocketError, failure.code == RP_SAVE_WRITE { saveFailed = true }
      if wasRunning, let previous, (try? previous.status().running) == 0 {
        try? previous.run(true)
      }
      throw error
    }
    clear()
    // Only a save writer needs synchronous retirement. A retained
    // RAM-less game remains readable for frame comparisons.
    if let previous, previous.hasSave {
      do {
        Game.owner.sync {}
        try Game.saveQueue.sync { try previous.close() }
      } catch {
        message = error.localizedDescription
      }
    }
    saveFailed = false
    saving = false
    lastSavePoll = 0
    playback = nil
    game = candidate
    resetDisplay()
    startDisplay()
    manual = true
    self.running = running
    refresh()
  }
  func replay(_ bundle: URL, initialSave: URL? = nil, paced: Bool = true) throws {
    guard let game, manual else { throw PocketError(code: Int32(RP_BUSY)) }
    let candidate = try Game(replaying: game, bundle: bundle, initialSave: initialSave, paced: paced)
    clear()
    if try game.status().running != 0 { try game.run(false) }
    playback = candidate
    resetDisplay()
    running = true
    refresh()
  }
  func endReplay() {
    playback = nil
    resetDisplay()
    refresh()
  }
  var canExport: Bool { manual && !running && !replaying && frame > 0 && !handoff }

  func exportReplay(to directory: URL, frames: [UInt64]) {
    guard canExport, let game else { return }
    change {
      try game.exportReplay(to: directory, frames: frames)
    } completion: { [weak self] result in
      switch result {
      case .success:
        self?.message = "Saved the replay to \(directory.path)"
      case .failure(let error as PocketError) where error.code == RP_FILE:
        self?.message = "Couldn’t save the replay. Check folder access and available space."
      case .failure(let error as PocketError) where error.code == RP_LIMIT:
        self?.message = "This replay exceeds the import limit. Try an earlier checkpoint."
      case .failure(let error):
        self?.message = error.localizedDescription
      }
    }
  }
  // Keep one outstanding read. Frames that arrive while it is pending are
  // retained by Rust, and the next tick picks up the latest one.
  func refresh() {
    let now = DispatchTime.now().uptimeNanoseconds
    if !saveFailed && now - lastSavePoll >= 250_000_000 { pollSave(now) }
    // A completed replay cannot publish more frames. Its last display read
    // drained the bounded PCM queue and handed the tail to the Mac mixer.
    guard !reading, !handoff, !replaying || running, let active = playback ?? game else { return }
    reading = true
    let ticket = generation
    let previous = frame
    Game.owner.async { [weak self] in
      let result = Result { try active.display(after: previous) }
      DispatchQueue.main.async { [weak self] in
        guard let self, self.generation == ticket else { return }
        self.reading = false
        self.present(result)
      }
    }
  }
  func retrySave() { pollSave(DispatchTime.now().uptimeNanoseconds) }

  private func cancelSavePoll() {
    savePoll &+= 1
    saving = false
  }

  private func pollSave(_ now: UInt64) {
    guard !saving, let game, game.hasSave else { return }
    let ticket = savePoll
    saving = true
    lastSavePoll = now
    Game.saveQueue.async { [weak self] in
      let result = Result { try game.flushSave() }
      DispatchQueue.main.async { [weak self] in
        guard let self, self.game === game, self.savePoll == ticket else { return }
        self.saving = false
        switch result {
        case .success:
          self.saveFailed = false
        case .failure(let error):
          self.saveFailed = true
          self.message = error.localizedDescription
        }
      }
    }
  }

  private func present(_ result: Result<Game.Display, Error>) {
    do {
      let update = try result.get()
      let status = update.status
      if !muted && (status.running != 0 || status.replay != 0) {
        audio.enqueue(update.samples, final: status.running == 0)
      } else {
        audio.stop()
      }
      if running != (status.running != 0) { running = status.running != 0 }
      if manual != (status.manual != 0) { manual = status.manual != 0 }
      if effective != status.buttons { effective = status.buttons }
      if status.faulted != 0 && !faulted {
        faulted = true
        clear()
        let address = String(format: "0x%04X", status.pc)
        let picture = status.frame == 0
          ? "No frame completed." : "Last completed frame: \(status.frame)."
        message = "Unsupported instruction at PC \(address). \(picture) Reopen the cartridge to restart."
      }
      guard let (n, data) = update.picture else { return }
      lcd.display(data)
      frame = n
    } catch {
      audio.stop()
      if playback != nil {
        endReplay()
      } else {
        timer?.invalidate()
        timer = nil
        running = false
      }
      message = error.localizedDescription
    }
  }
  func grant() { transfer(granting: true) }
  func reclaim() { transfer(granting: false) }
  private func transfer(granting: Bool) {
    guard !replaying, manual == granting, !granting || !faulted, let game else { return }
    clear()
    change { if granting { try game.grant() } else { try game.reclaim() } }
  }
  func togglePause() {
    guard manual, !faulted, let game else { return }
    if running {
      audio.stop()
      clear()
    }
    let resume = !running
    change { try game.run(resume) }
  }
  private func change(
    _ operation: @escaping @Sendable () throws -> Void,
    completion: ((Result<Void, Error>) -> Void)? = nil
  ) {
    guard !handoff else { return }
    generation &+= 1
    let ticket = generation
    reading = false
    handoff = true
    manual = false
    Game.owner.async { [weak self] in
      let result = Result { try operation() }
      DispatchQueue.main.async { [weak self] in
        guard let self, self.generation == ticket else { return }
        self.handoff = false
        if let completion {
          completion(result)
        } else if case .failure(let error) = result {
          self.message = error.localizedDescription
        }
        self.refresh()
      }
    }
  }
  func input(_ button: ButtonID, down: Bool, key: Bool = false) {
    guard manual && running else { return }
    guard ((key ? keyboard : pointer) & button.mask != 0) != down else { return }
    if key {
      keyboard = update(keyboard, button, down)
    } else {
      pointer = update(pointer, button, down)
    }
    send()
  }
  func activate(_ button: ButtonID) {
    guard manual && running else { return }
    releases[button]?.cancel()
    pulse |= button.mask
    send()
    releases[button] = Task { [weak self] in
      try? await Task.sleep(for: .milliseconds(110))
      guard !Task.isCancelled, let self else { return }
      pulse &= ~button.mask
      send()
      releases[button] = nil
    }
  }
  private func update(_ mask: UInt8, _ button: ButtonID, _ down: Bool) -> UInt8 {
    down ? mask | button.mask : mask & ~button.mask
  }
  private func send() {
    guard manual, !faulted, let game else { return }
    let mask = keyboard | pointer | pulse
    let ticket = generation
    Game.owner.async { [weak self] in
      do { try game.set(mask) } catch {
        DispatchQueue.main.async { [weak self] in
          guard self?.generation == ticket else { return }
          self?.message = error.localizedDescription
        }
      }
    }
  }
  func releasePointer() {
    guard pointer != 0 else { return }
    pointer = 0
    send()
  }
  func clear() {
    for release in releases.values { release.cancel() }
    releases.removeAll()
    keyboard = 0
    pointer = 0
    pulse = 0
    send()
  }
}
