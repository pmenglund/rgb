// SPDX-License-Identifier: MIT
import AppKit
import SwiftUI

@main @MainActor final class StudioApp: NSObject, NSApplicationDelegate, NSWindowDelegate {
  static func main() {
    let app = NSApplication.shared
    let delegate = StudioApp()
    app.delegate = delegate
    app.setActivationPolicy(.regular)
    withExtendedLifetime(delegate) { app.run() }
  }

  private var windows: [NSWindow: Project] = [:]
  private var welcome: NSWindow?
  var designProgress: NSPanel?
  var active: Project? { NSApp.mainWindow.flatMap { windows[$0] } }
  func applicationDidFinishLaunching(_ notification: Notification) {
    PrivateFiles.reap("Handoffs")
    PrivateFiles.reap("Recovery")
    installMenu()
    guard ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] == nil else { return }
    DistributedNotificationCenter.default().addObserver(
      self, selector: #selector(receive(_:)), name: Handoff.event, object: nil)
    if let i = CommandLine.arguments.firstIndex(of: "--project"),
      CommandLine.arguments.indices.contains(i + 1)
    {
      attempt { _ = try show(URL(fileURLWithPath: CommandLine.arguments[i + 1])) }
    }
    if windows.isEmpty { start() }
    NSApp.activate(ignoringOtherApps: true)
  }

  func start() {
    let panel = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 520, height: 370), styleMask: [.titled, .closable],
      backing: .buffered, defer: false)
    panel.title = "RGB Studio"
    panel.isReleasedWhenClosed = false
    panel.contentView = NSHostingView(
      rootView: VStack(spacing: 16) {
        Image(systemName: "square.grid.3x3.square").font(.system(size: 54)).foregroundStyle(.tint)
        Text("RGB Studio").font(.largeTitle.bold())
        Text("Rooms, sprites and Rust for Game Boy").foregroundStyle(.secondary)
        Button("New Game From Design…", systemImage: "doc.badge.plus") { [weak self] in
          self?.newGameFromDesign()
        }.buttonStyle(.borderedProminent).controlSize(.large)
        HStack {
          Button("New Game From Template…") { [weak self] in self?.createGame() }
          Button("Open Project…") { [weak self] in self?.open() }
        }
        Button("Try Pressure Plate in Pocket") { [weak self] in self?.example() }.buttonStyle(.link)
        Text("Pause with ⌘P in Pocket, then click an object.").font(.caption)
      }.padding(30).frame(maxWidth: .infinity, maxHeight: .infinity))
    welcome = panel
    panel.center()
    panel.makeKeyAndOrderFront(nil)
  }

  func attempt(_ block: () throws -> Void) {
    do { try block() } catch CocoaError.userCancelled { return } catch {
      NSAlert(error: error).runModal()
    }
  }
  @objc func open() {
    let dialog = NSOpenPanel()
    dialog.canChooseFiles = false
    dialog.canChooseDirectories = true
    dialog.prompt = "Open Project"
    if dialog.runModal() == .OK, let root = dialog.url { attempt { _ = try show(root) } }
  }
  func show(_ root: URL) throws -> Project {
    let location = root.standardizedFileURL
    if let (window, p) = windows.first(where: { $0.value.root.path == location.path }) {
      window.makeKeyAndOrderFront(nil)
      return p
    }
    let project = try Project(root: location)
    try project.beginDraftRecovery()
    let w = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 1160, height: 740),
      styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: false
    )
    w.title = project.name + " — RGB Studio"
    w.isReleasedWhenClosed = false
    w.delegate = self
    w.contentView = NSHostingView(rootView: Workspace(project: project))
    windows[w] = project
    welcome?.close()
    w.center()
    w.makeKeyAndOrderFront(nil)
    return project
  }

  func focusLive(_ packet: Handoff) throws {
    guard let id = packet.liveID,
      let (window, p) = windows.first(where: { $0.value.launches[id] == packet.revision })
    else { throw StudioError("The game window closed. Play again from RGB Studio.") }
    let map = try BuildMap(
      authorized: PrivateFiles.base.appendingPathComponent("Live/" + id.uuidString),
      for: packet.capture.state)
    try p.focus(packet, map: map)
    window.makeKeyAndOrderFront(nil)
  }

  @objc func receive(_ note: Notification) {
    guard let packet = try? Handoff.receive(note) else { return }
    attempt {
      if packet.liveID != nil {
        try focusLive(packet)
        return
      }
      let base = try PrivateFiles.folder("Builds")
      var root = base.appendingPathComponent(packet.capture.state.rom)
      if !FileManager.default.fileExists(atPath: root.path) {
        let chooser = NSOpenPanel()
        chooser.canChooseDirectories = true
        chooser.canChooseFiles = false
        chooser.message =
          "Choose the trusted build \(packet.capture.state.rom.prefix(10)) to verify this capture."
        guard chooser.runModal() == .OK, let selected = chooser.url else { return }
        root = selected
      }
      let map = try BuildMap(authorized: root, for: packet.capture.state)
      try ensureStudio(map.receipt.revision == packet.revision)
      let project = try PrivateFiles.folder("Projects").appendingPathComponent(
        packet.capture.state.rom)
      if !FileManager.default.fileExists(atPath: project.path) {
        let confirm = NSAlert()
        confirm.messageText = "Create an editable copy of this build?"
        confirm.informativeText = "The captured source and running game will stay unchanged."
        confirm.addButton(withTitle: "Create Copy")
        confirm.addButton(withTitle: "Cancel")
        guard confirm.runModal() == .alertFirstButtonReturn else { return }
        let stage = project.deletingLastPathComponent().appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(
          at: stage, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        defer { try? FileManager.default.removeItem(at: stage) }
        try ensureStudio(map.inputs.count <= 256)
        for (name, hash) in map.inputs {
          let data = try SourceFile.read(name, in: map.source).bytes
          try ensureStudio(data.fingerprint == hash)
          let out = stage.appendingPathComponent(name)
          try FileManager.default.createDirectory(
            at: out.deletingLastPathComponent(), withIntermediateDirectories: true)
          try PrivateFiles.write(data, at: out)
        }
        try PrivateFiles.write(
          Data("rgb-inspection-copy-v1\n".utf8), at: stage.appendingPathComponent(".rgb-project"))
        try FileManager.default.moveItem(at: stage, to: project)
      }
      let p = try show(project)
      try p.focus(packet, map: map)
      p.buildFolder = root
    }
  }

  func windowShouldClose(_ sender: NSWindow) -> Bool {
    guard let p = windows[sender] else { return true }
    if p.busy {
      let alert = NSAlert()
      alert.messageText = "An operation is still running."
      alert.addButton(withTitle: "Keep Open")
      if let command = p.runningCommand {
        alert.addButton(withTitle: "Cancel Command")
        if alert.runModal() == .alertSecondButtonReturn { command.stop() }
      } else {
        alert.runModal()
      }
      return false
    }
    guard p.dirty else { return true }
    let alert = NSAlert()
    alert.messageText = "Save changes to \(p.name) before closing?"
    alert.addButton(withTitle: "Save")
    alert.addButton(withTitle: "Discard").hasDestructiveAction = true
    alert.addButton(withTitle: "Cancel").keyEquivalent = "\u{1b}"
    do {
      return try p.finishClosing(alert.runModal())
    } catch {
      NSAlert(error: error).runModal()
      return false
    }
  }
  func windowWillClose(_ notification: Notification) {
    if let window = notification.object as? NSWindow {
      if let project = windows.removeValue(forKey: window) {
        project.endDraftRecovery()
        project.purgeLaunches()
      }
    }
  }
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    if let designProgress {
      designProgress.makeKeyAndOrderFront(nil)
      return .terminateCancel
    }
    for w in windows.keys where !windowShouldClose(w) { return .terminateCancel }
    for project in windows.values {
      project.endDraftRecovery()
      project.purgeLaunches()
    }
    return .terminateNow
  }
  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool
  {
    if !flag && windows.isEmpty { start() }
    return true
  }

  @objc func save() { active?.handle { try active?.save() } }
  @objc func undoEdit() { active?.undo() }
  @objc func redoEdit() { active?.undo(true) }
  func installMenu() {
    let bar = NSMenu()
    func menu(_ name: String) -> NSMenu {
      let child = NSMenu(title: name)
      bar.addItem(withTitle: name, action: nil, keyEquivalent: "").submenu = child
      return child
    }
    menu("RGB Studio").addItem(
      withTitle: "Quit RGB Studio", action: #selector(NSApplication.terminate(_:)),
      keyEquivalent: "q")
    let file = menu("File")
    file.addItem(withTitle: "New…", action: #selector(createGame), keyEquivalent: "n").target = self
    file.addItem(
      withTitle: "New Game From Design…", action: #selector(newGameFromDesign), keyEquivalent: "N"
    ).target = self
    file.addItem(withTitle: "Open…", action: #selector(open), keyEquivalent: "o").target = self
    file.addItem(withTitle: "Save", action: #selector(save), keyEquivalent: "s").target = self
    file.addItem(
      withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
    let edit = menu("Edit")
    edit.addItem(withTitle: "Undo", action: #selector(undoEdit), keyEquivalent: "z").target = self
    edit.addItem(withTitle: "Redo", action: #selector(redoEdit), keyEquivalent: "Z").target = self
    for (title, key, action) in [
      ("Cut", "x", "cut:"), ("Copy", "c", "copy:"), ("Paste", "v", "paste:"),
      ("Select All", "a", "selectAll:"),
    ] {
      edit.addItem(withTitle: title, action: Selector(action), keyEquivalent: key)
    }
    installGameMenu(menu("Game"))
    NSApp.mainMenu = bar
  }
}

extension Project {
  func finishClosing(_ response: NSApplication.ModalResponse) throws -> Bool {
    switch response {
    case .alertFirstButtonReturn:
      try save()
      return !dirty
    case .alertSecondButtonReturn: return true
    default: return false
    }
  }
}
