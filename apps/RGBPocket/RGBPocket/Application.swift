import AppKit
import SwiftUI
import UniformTypeIdentifiers

final class ConsoleWindow: NSWindow {
  weak var player: Player?
  override var canBecomeKey: Bool { true }
  override var canBecomeMain: Bool { true }
  override func sendEvent(_ event: NSEvent) {
    if event.type == .keyDown || event.type == .keyUp,
      player?.manual == true, player?.running == true,
      !(firstResponder is NSControl || firstResponder is NSText) || event.type == .keyUp,
      !event.modifierFlags.contains(.command) || event.type == .keyUp,
      let id = ButtonID.mapped(event)
    {
      if !event.isARepeat { player?.input(id, down: event.type == .keyDown, key: true) }
      return
    }
    if event.type == .leftMouseUp { player?.releasePointer() }
    super.sendEvent(event)
  }
  override func cancelOperation(_ sender: Any?) { player?.clear() }
}

#if !POCKET_EXERCISE
  @main
#endif
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
  static func main() {
    let app = NSApplication.shared
    let delegate = AppDelegate(player: Player())
    app.delegate = delegate
    app.setActivationPolicy(.regular)
    withExtendedLifetime(delegate) { app.run() }
  }
  let player: Player

  init(player: Player) {
    self.player = player
    super.init()
  }
  private(set) var window: ConsoleWindow?
  private var alerts: Any?

  func applicationDidFinishLaunching(_ notification: Notification) {
    PrivateFiles.reap("Handoffs")
    installMenu()
    if ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil { return }
    showWindow()
    let args = CommandLine.arguments
    if let i = args.firstIndex(of: "--rom"), args.indices.contains(i + 1) {
      perform { try player.open(URL(fileURLWithPath: args[i + 1])) }
    }
    NSApp.activate(ignoringOtherApps: true)
  }

  func showWindow() {
    let w = ConsoleWindow(
      contentRect: NSRect(x: 0, y: 0, width: 400, height: 680),
      styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
      backing: .buffered, defer: false)
    w.title = "RGB Pocket"
    w.titleVisibility = .hidden
    w.titlebarAppearsTransparent = true
    w.isOpaque = false
    w.backgroundColor = .clear
    w.isMovableByWindowBackground = true
    w.isReleasedWhenClosed = false
    w.contentAspectRatio = NSSize(width: 400, height: 680)
    w.contentMinSize = NSSize(width: 300, height: 510)
    w.player = player
    w.delegate = self
    w.contentView = NSHostingView(rootView: Handheld(player: player).ignoresSafeArea())
    w.center()
    window = w
    w.makeKeyAndOrderFront(nil)
    player.startDisplay()
    alerts = player.$message.compactMap { $0 }.receive(on: RunLoop.main).sink { [weak self] _ in
      self?.presentError()
    }
  }
  private func presentError() {
    guard let window, window.attachedSheet == nil, let message = player.message else { return }
    player.message = nil
    let alert = NSAlert()
    alert.messageText = "RGB Pocket"
    alert.informativeText = message
    alert.beginSheetModal(for: window) { [weak self] _ in
      DispatchQueue.main.async { self?.presentError() }
    }
  }
  func windowDidResignKey(_ notification: Notification) { player.clear() }
  func applicationDidResignActive(_ notification: Notification) { player.clear() }
  func windowShouldClose(_ sender: NSWindow) -> Bool { player.close() }
  func windowWillClose(_ notification: Notification) {
    // AppKit skips windowShouldClose for a programmatic close.
    if player.game != nil { player.close() }
    window = nil
  }
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    player.close() ? .terminateNow : .terminateCancel
  }
  func applicationWillTerminate(_ notification: Notification) {
    Game.owner.sync {}
    Game.saveQueue.sync {}
  }
  func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
  func application(_ sender: NSApplication, openFile filename: String) -> Bool {
    do {
      try player.open(URL(fileURLWithPath: filename))
      return true
    } catch {
      player.message = error.localizedDescription
      return false
    }
  }

  private func perform(_ op: () throws -> Void) {
    do { try op() } catch { player.message = error.localizedDescription }
  }
  @objc func openROM() {
    let panel = NSOpenPanel()
    panel.allowedContentTypes = ["gb", "gbc"].compactMap { UTType(filenameExtension: $0) }
    panel.title = "Open Cartridge"
    if panel.runModal() == .OK, let url = panel.url { perform { try player.open(url) } }
  }
  @objc func importReplay() {
    let panel = NSOpenPanel()
    panel.allowedContentTypes = [.json]
    panel.title = "Select replay.json for the Current Cartridge"
    if panel.runModal() == .OK, let url = panel.url {
      guard url.lastPathComponent == "replay.json" else {
        player.message = "Choose replay.json."
        return
      }
      let bundle = url.deletingLastPathComponent()
      do {
        try player.replay(bundle)
      } catch let error as PocketError where error.code == RP_INITIAL_SAVE {
        let savePanel = NSOpenPanel()
        savePanel.title = "Select a Private Copy of the Initial Battery Save"
        if savePanel.runModal() == .OK, let save = savePanel.url {
          perform { try player.replay(bundle, initialSave: save) }
        }
      } catch {
        player.message = error.localizedDescription
      }
    }
  }
  static func checkpoints(_ text: String, within bounds: ClosedRange<UInt64>) -> [UInt64]? {
    var frames: [UInt64] = []
    for part in text.components(separatedBy: ",") {
      guard let frame = UInt64(part.trimmingCharacters(in: .whitespaces)),
        bounds.contains(frame), frame > (frames.last ?? 0)
      else { return nil }
      frames.append(frame)
    }
    return frames
  }
  @objc func exportReplay() {
    guard player.canExport, let game = player.game else { return }
    perform {
      let bounds = try game.exportBounds()
      let panel = NSOpenPanel()
      panel.title = "Export Replay"
      panel.prompt = "Export"
      panel.canChooseFiles = false
      panel.canChooseDirectories = true
      panel.canCreateDirectories = true
      panel.message = "Choose a private location. Shared or synced folders may expose screenshots, inputs and game state. Playback ends at the last selected frame."
      let label = NSTextField(labelWithString:
        "Checkpoint frames (\(bounds.lowerBound)–\(bounds.upperBound)), separated by commas")
      let field = NSTextField(string: String(bounds.upperBound))
      field.setAccessibilityLabel(label.stringValue)
      let stack = NSStackView(views: [label, field])
      stack.orientation = .vertical
      stack.alignment = .leading
      field.widthAnchor.constraint(equalTo: label.widthAnchor).isActive = true
      stack.setFrameSize(stack.fittingSize)
      panel.accessoryView = stack
      panel.isAccessoryViewDisclosed = true
      guard panel.runModal() == .OK, let parent = panel.url, game === player.game else { return }
      guard let frames = Self.checkpoints(field.stringValue, within: bounds) else {
        player.message = "Enter frame numbers from \(bounds.lowerBound) to \(bounds.upperBound) in increasing order, separated by commas."
        return
      }
      let folder = parent.appendingPathComponent("RGB Replay \(UUID().uuidString)", isDirectory: true)
      player.exportReplay(to: folder, frames: frames)
    }
  }
  @objc func endReplay() { player.endReplay() }
  @objc func configureHistory() {
    let alert = NSAlert()
    alert.messageText = "Frame History"
    alert.informativeText =
      "Choose how much play to keep for inspection and replay export. This setting applies the next time you open a cartridge."
    let choices = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: 260, height: 26))
    choices.setAccessibilityLabel("History duration")
    choices.addItem(withTitle: "Latest frame only")
    for seconds in 1...rp_max_history_seconds() {
      choices.addItem(withTitle: seconds == 1 ? "1 second" : "\(seconds) seconds")
    }
    choices.selectItem(at: Int(player.historySeconds))
    alert.accessoryView = choices
    alert.addButton(withTitle: "Save")
    alert.addButton(withTitle: "Cancel")
    if alert.runModal() == .alertFirstButtonReturn {
      player.historySeconds = UInt32(choices.indexOfSelectedItem)
    }
  }
  @objc func inspectFrame() { player.inspector.open(player) }
  @objc func previousObject() { player.inspector.cycle(backward: true) }
  @objc func nextObject() { player.inspector.cycle(backward: false) }
  @objc func pause() { player.togglePause() }
  @objc func mute() { player.muted.toggle() }
  @objc func grant() { player.grant() }
  @objc func reclaim() { player.reclaim() }
  @objc func retrySave() { player.retrySave() }
  @objc func copyPath() {
    guard let path = player.game?.directory?.path else { return }
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(path, forType: .string)
  }
  @objc func controls() {
    let alert = NSAlert()
    alert.messageText = "RGB Pocket Controls"
    alert.informativeText =
      """
      Move with the arrow keys. X presses A and Z presses B. Space selects and Return starts. \
      In RGB Arcade, hold Space and Return together for half a second, then release both to \
      return to the menu. Hold a control with the pointer or press it with VoiceOver.

      Pause with ⌘P. Click an object or press ⌘J to inspect the frame. \
      Use ⌘[ and ⌘] to move between objects in the inspector.

      Copy the session path to inspect this game with rgb-pocket-mcp --observe. \
      Grant control once to allow --control. Reclaim control and resume to play again.
      """
    alert.runModal()
  }
  private func installMenu() {
    let bar = NSMenu()
    func menu(_ title: String) -> NSMenu {
      let item = bar.addItem(withTitle: title, action: nil, keyEquivalent: "")
      let submenu = NSMenu(title: title)
      item.submenu = submenu
      return submenu
    }
    func item(_ menu: NSMenu, _ title: String, _ action: Selector, _ key: String = "") {
      menu.addItem(withTitle: title, action: action, keyEquivalent: key).target = self
    }
    let app = menu("RGB Pocket")
    item(app, "Frame History…", #selector(configureHistory), ",")
    item(app, "Controls & Inspection…", #selector(controls), "/")
    app.addItem(.separator())
    app.addItem(
      withTitle: "Quit RGB Pocket", action: #selector(NSApplication.terminate(_:)),
      keyEquivalent: "q")
    let file = menu("File")
    item(file, "Open Cartridge…", #selector(openROM), "o")
    item(file, "Export Replay…", #selector(exportReplay), "e")
    item(file, "Import Replay…", #selector(importReplay), "i")
    item(file, "Return to Game", #selector(endReplay))
    file.addItem(
      withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
    let play = menu("Game")
    item(play, "Pause or Resume", #selector(pause), "p")
    item(play, "Inspect Frame…", #selector(inspectFrame), "j")
    item(play, "Previous Inspected Object", #selector(previousObject), "[")
    item(play, "Next Inspected Object", #selector(nextObject), "]")
    item(play, "Mute Sound", #selector(mute))
    item(play, "Retry Battery Save", #selector(retrySave))
    play.addItem(.separator())
    item(play, "Copy Session Path", #selector(copyPath))
    item(play, "Grant Codex Control Once", #selector(grant))
    item(play, "Reclaim Control", #selector(reclaim))
    NSApp.mainMenu = bar
  }
}

extension AppDelegate: NSMenuItemValidation {
  func validateMenuItem(_ item: NSMenuItem) -> Bool {
    switch item.action {
    case #selector(mute):
      item.state = player.muted ? .on : .off
      return true
    case #selector(inspectFrame): return player.game != nil && !player.running && player.frame > 0
    case #selector(previousObject), #selector(nextObject): return player.inspector.canCycle
    case #selector(exportReplay): return player.canExport
    case #selector(importReplay): return player.manual
    case #selector(retrySave): return player.saveFailed
    case #selector(grant), #selector(pause): return player.manual && !player.faulted
    case #selector(reclaim):
      return player.game != nil && !player.manual && !player.replaying && !player.handoff
    case #selector(copyPath): return player.game != nil && !player.replaying
    case #selector(endReplay): return player.replaying
    default: return true
    }
  }
}
