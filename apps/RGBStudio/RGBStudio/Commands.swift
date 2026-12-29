// SPDX-License-Identifier: MIT
import SwiftUI

@MainActor enum Tools {
  static let starters = GameStarter.allCases.map(\.rawValue)
  nonisolated static func requireObjects(_ cli: URL) throws {
    let response = try? Run.execute(cli, ["studio-world-version"], limit: 64, timeout: 8)
    try ensureStudio(
      response == Data("3\n".utf8),
      "This RGB command does not confirm Objects support. Use Game → Configure Tools to select Tools/bin/rgb from this Studio installation."
    )
  }
  static func locate() throws -> URL {
    let home = FileManager.default.homeDirectoryForCurrentUser
    let defaultCLI = home.appendingPathComponent(".local/bin/rgb")
    let saved = UserDefaults.standard.url(forKey: "RGBExecutable")
    if let url = [
      saved,
      Bundle.main.bundleURL.deletingLastPathComponent().appendingPathComponent("Tools/bin/rgb"),
      defaultCLI,
    ].compactMap({ $0 }).first(where: { FileManager.default.isExecutableFile(atPath: $0.path) }) {
      return url
    }
    return try choose()
  }
  static func choose() throws -> URL {
    let panel = NSOpenPanel()
    panel.message =
      "Choose a trusted installation of the RGB command. Opening a project does not run it."
    panel.prompt = "Use RGB"
    guard panel.runModal() == .OK, let url = panel.url,
      FileManager.default.isExecutableFile(atPath: url.path)
    else { throw StudioError("RGB is unavailable. Choose an installation in the Game menu.") }
    UserDefaults.standard.set(url, forKey: "RGBExecutable")
    return url
  }
}

extension Project {
  func command(_ args: [String], setup: Bool = false) {
    guard !busy else { return }
    handle {
      if !setup {
        try ensureStudio(
          !inspection, "Use Try on a reviewed source proposal for inspection builds.")
        if dirty {
          let dialog = NSAlert()
          dialog.messageText = "Save before running \(args[0])?"
          dialog.addButton(withTitle: "Save and Continue")
          dialog.addButton(withTitle: "Cancel")
          guard dialog.runModal() == .alertFirstButtonReturn else { return }
          try save()
        }
        try verifyDisk()
        if !trusted {
          let dialog = NSAlert()
          dialog.messageText = "Trust this project's build scripts?"
          dialog.informativeText =
            "Play, Test and Measure execute local code from \(root.path). Only continue if you trust this project."
          dialog.addButton(withTitle: "Trust for This Window")
          dialog.addButton(withTitle: "Cancel")
          guard dialog.runModal() == .alertFirstButtonReturn else { return }
          trusted = true
        }
      }
      if args == RuleReport.arguments { ruleResult = nil }
      let cli = try Tools.locate()
      let receipt = try setup ? nil : BuildInputs(root)
      try ensureStudio(
        setup
          || saved.allSatisfy {
            $0.key == settingsFile
              || ($0.key == spriteSource && original[spriteSource] == nil
                && receipt?.files[spriteSource] == nil)
              || receipt?.files[$0.key] == $0.value
          },
        "A project file changed before the build.")
      let ticket = UUID()
      let dir = try setup ? nil : PrivateFiles.folder("Runs/" + ticket.uuidString)
      let handle = CommandHandle()
      runningCommand = handle
      let needsObjects = linked && !setup
      let submitted = revision
      busy = true
      status = "Running rgb " + args.joined(separator: " ") + "…"
      Task {
        defer {
          busy = false
          runningCommand = nil
        }
        defer {
          if launches[ticket] == nil, let dir {
            try? FileManager.default.removeItem(at: dir)
            try? FileManager.default.removeItem(
              at: PrivateFiles.base.appendingPathComponent("Live/" + ticket.uuidString))
          }
        }
        do {
          let result = try await Task.detached {
            if needsObjects { try Tools.requireObjects(cli) }
            if let dir, let receipt { try receipt.stage(in: dir) }
            let output = try Run.execute(
              cli, args, directory: dir, limit: 2_097_152, timeout: 600,
              showErrors: args.first != "stats", handle: handle)
            if let dir, let receipt {
              let actual = try BuildInputs(dir)
              try ensureStudio(
                actual.digest == receipt.digest,
                "A source input changed during the build. Results withheld.")
            }
            return output
          }.value
          if let receipt {
            let current = try BuildInputs(root)
            try ensureStudio(
              current.digest == receipt.digest, "Project changed externally. Results withheld.")
          }
          if args.first == "play", let dir, let receipt {
            launches[ticket] =
              try args.contains("--inspect") ? receipt.publish(dir, id: ticket) : receipt.digest
          }
          if args == RuleReport.arguments, let receipt {
            try acceptRules(
              result, inputs: receipt.digest, submitted: submitted,
              suite: receipt.files[RuleReport.file])
            return
          }
          let output = String(decoding: result, as: UTF8.self)
          buildLog = String(output.suffix(8000))
          if args.first == "stats" {
            try ensureStudio(
              CartridgeReport.read(result) != nil,
              "Unsupported statistics report. Check the RGB version.")
            previousMeasurement = measurement
            measurement = result
            measuredRevision = submitted
            measuredInputs = receipt?.digest
            includeBudget = false
            section = .budget
          }
          status =
            "\(args[0].capitalized) finished · inputs \(receipt?.digest.prefix(12) ?? "tools")"
            + (submitted != revision ? " · newer draft open" : "")
        } catch {
          buildLog = error.localizedDescription
          status =
            args == RuleReport.arguments
            ? "Rule check stopped · see diagnostics."
            : "\(args[0].capitalized) failed · see diagnostics. Check Game → Configure Tools."
          showLog = true
        }
      }
    }
  }
}

extension StudioApp {
  @objc func createGame() {
    if let designProgress {
      designProgress.makeKeyAndOrderFront(nil)
      return
    }
    attempt {
      let cli = try Tools.locate()
      let panel = NSSavePanel()
      panel.title = "New RGB Game"
      panel.nameFieldStringValue = "my-game"
      let choice = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: 260, height: 32))
      choice.addItems(withTitles: GameStarter.allCases.map(\.title))
      choice.toolTip =
        "Choose Objects for reusable players, sentries and items, camera for a scrolling world or relay-rules for Rust interactions."
      choice.setAccessibilityLabel("Template")
      panel.accessoryView = choice
      guard panel.runModal() == .OK, let url = panel.url,
        let template = choice.titleOfSelectedItem?.lowercased()
      else { return }
      try ensureStudio(!FileManager.default.fileExists(atPath: url.path), "Choose a new folder.")
      Task {
        do {
          _ = try await Task.detached {
            if template == "objects" { try Tools.requireObjects(cli) }
            return try Run.execute(
              cli, ["new", "--template", template, url.path], showErrors: true)
          }.value
          _ = try show(url)
        } catch { NSAlert(error: error).runModal() }
      }
    }
  }
  @objc func selectTools() {
    attempt {
      _ = try Tools.choose()
      active?.command(["doctor", "--json"], setup: true)
    }
  }
  @objc func setupTools() { active?.command(["setup"], setup: true) }
  @objc func testGame() { active?.command(["test"]) }
  @objc func playGame() { active?.command(["play"]) }
  @objc func inspectGame() { active?.command(["play", "--inspect"]) }
  @objc func example() {
    attempt {
      let builds = try PrivateFiles.folder("Builds")
      let items = try FileManager.default.contentsOfDirectory(
        at: builds, includingPropertiesForKeys: nil)
      let options = items.filter {
        PrivateFiles.validDigest($0.lastPathComponent)
          && $0.lastPathComponent.hasPrefix("aacf2bf63c4b183d")
      }
      guard options.count == 1, let folder = options.first else {
        throw StudioError(
          "Prepare the private Pressure Plate examples first. See RGB Studio’s setup guide.")
      }
      let rom = folder.appendingPathComponent("game.gb")
      try ensureStudio(
        try SourceFile.read("game.gb", in: folder).bytes.fingerprint == folder.lastPathComponent)
      let configuration = NSWorkspace.OpenConfiguration()
      configuration.createsNewApplicationInstance = true
      configuration.arguments = ["--rom", rom.path]
      let pocket = try Handoff.sibling("RGBPocket")
      Task {
        do {
          _ = try await NSWorkspace.shared.openApplication(at: pocket, configuration: configuration)
        } catch { NSAlert(error: error).runModal() }
      }
    }
  }
  @objc func measure() { active?.command(["stats", "--frames", "300", "--json"]) }
  func installGameMenu(_ menu: NSMenu) {
    for (title, action, key) in [
      ("Play in RGB Pocket", #selector(playGame), "r"),
      ("Play with Inspection", #selector(inspectGame), "R"),
      ("Pressure Plate Example", #selector(example), ""), ("Test", #selector(testGame), "t"),
      ("Measure Cartridge", #selector(measure), "m"),
      ("Configure Tools…", #selector(selectTools), ""),
      ("Run RGB Setup", #selector(setupTools), ""),
    ] {
      menu.addItem(withTitle: title, action: action, keyEquivalent: key).target = self
    }
  }
}
