// SPDX-License-Identifier: MIT
import Security
import SwiftUI
import UniformTypeIdentifiers

@MainActor private final class DesignChoices: ObservableObject {
  @Published var game: GameSettings
  @Published var includeIntent = false
  @Published var design: GameDesign

  init(_ design: GameDesign) {
    self.design = design
    game = design.recommendation ?? GameSettings(name: "my-game", template: .blank, target: .dmg)
  }

  func refresh(_ updated: GameDesign) {
    if updated.intent != design.intent { includeIntent = false }
    if game == design.recommendation, let changed = updated.recommendation { game = changed }
    design = updated
  }
}

private struct DesignReview: View {
  @ObservedObject var choices: DesignChoices

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      if let original = choices.design.recommendation {
        Text(
          "SPEC.md suggests \(original.name) · \(original.template.rawValue) · \(original.target.rawValue)"
        )
        .font(.headline).lineLimit(2)
      } else {
        Text("No RGB header in SPEC.md. Choose your starting point.").font(.headline)
      }
      Grid(alignment: .leading, verticalSpacing: 8) {
        GridRow {
          Text("Game folder")
          TextField("my-game", text: $choices.game.name)
            .accessibilityLabel("New game folder name")
        }
        GridRow {
          Text("Template")
          Picker("Template", selection: $choices.game.template) {
            ForEach(GameStarter.allCases, id: \.self) { Text($0.title) }
          }.labelsHidden()
        }
        GridRow {
          Text("Hardware")
          Picker("Hardware", selection: $choices.game.target) {
            ForEach(GameTarget.allCases, id: \.self) { Text($0.label) }
          }.labelsHidden()
        }
      }
      Text(choices.game.template.summary).foregroundStyle(.secondary)
        .fixedSize(horizontal: false, vertical: true).frame(minHeight: 38, alignment: .topLeading)
      if choices.design.intent != nil {
        Toggle("Also copy the adjacent INTENT.md", isOn: $choices.includeIntent)
          .help(choices.design.folder.appendingPathComponent("INTENT.md").path)
      }
      Text("Studio copies SPEC.md unchanged. You can open the starter in Codex to plan your game.")
        .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }.frame(width: 420, alignment: .leading).padding(14)
  }
}

extension StudioApp {
  @objc func newGameFromDesign() {
    if let designProgress {
      designProgress.makeKeyAndOrderFront(nil)
      return
    }
    attempt {
      let source = NSOpenPanel()
      source.title = "New Game From Design"
      source.message = "Choose your game’s SPEC.md"
      source.prompt = "Review Design"
      source.allowedContentTypes = [UTType(filenameExtension: "md") ?? .plainText]
      source.resolvesAliases = false
      guard source.runModal() == .OK, let spec = source.url else { return }
      let design = try GameDesign(url: spec)
      let cli = try Tools.locate()
      Task { await reviewDesign(design, spec: spec, cli: cli) }
    }
  }

  private func reviewDesign(_ initial: GameDesign, spec: URL, cli: URL) async {
    let choices = DesignChoices(initial)
    let panel = NSOpenPanel()
    panel.title = "New Game From Design"
    panel.message = "Choose where to create the new game folder."
    panel.prompt = "Create Game"
    panel.canChooseFiles = false
    panel.canChooseDirectories = true
    panel.canCreateDirectories = true
    let view = NSHostingView(rootView: DesignReview(choices: choices))
    view.setFrameSize(view.fittingSize)
    panel.accessoryView = view
    panel.isAccessoryViewDisclosed = true
    while panel.runModal() == .OK, let parent = panel.url {
      let game = choices.game
      panel.directoryURL = parent
      let handle = CommandHandle()
      let root: URL
      do {
        _ = try game.destination(in: parent)
        let design = choices.design
        let includeIntent = choices.includeIntent
        let progress = NSPanel(
          contentRect: NSRect(x: 0, y: 0, width: 360, height: 100),
          styleMask: [.titled], backing: .buffered, defer: false)
        progress.title = "Creating " + game.name
        progress.contentView = NSHostingView(
          rootView: HStack(spacing: 12) {
            ProgressView().controlSize(.small)
            Text("Preparing the starter…")
            Button("Cancel") { handle.stop() }.keyboardShortcut(.cancelAction)
          }.padding())
        designProgress = progress
        progress.center()
        progress.makeKeyAndOrderFront(nil)
        defer {
          progress.orderOut(nil)
          designProgress = nil
        }
        root = try await Task.detached {
          if game.template == .objects {
            try Tools.requireObjects(cli)
            try Tools.requireAudio(cli)
          }
          return try design.create(
            in: parent, settings: game, includeIntent: includeIntent, command: handle
          ) { args in
            _ = try Run.execute(cli, args, showErrors: true, handle: handle)
          }
        }.value
      } catch {
        if !handle.cancelled { NSAlert(error: error).runModal() }
        do { choices.refresh(try GameDesign(url: spec)) } catch {
          NSAlert(error: error).runModal()
          return
        }
        continue
      }
      attempt {
        let project = try show(root)
        project.status =
          "Created \(game.template.rawValue) for \(game.target.rawValue). Open in Codex to plan from SPEC.md."
      }
      return
    }
  }
}

enum CodexDesktop {
  // Match the signed macOS desktop app, including its ChatGPT display name.
  static func resolve(in applications: [URL]) throws -> URL {
    let identity =
      #"identifier "com.openai.codex" and anchor apple generic and certificate leaf[subject.OU] = "2DC432GLL2""#
    var requirement: SecRequirement?
    let flags = SecCSFlags()
    guard
      SecRequirementCreateWithString(identity as CFString, flags, &requirement) == errSecSuccess,
      let requirement
    else { throw StudioError("Could not check the Codex app identity.") }
    for base in applications {
      for name in ["Codex.app", "ChatGPT.app"] {
        let url = base.appendingPathComponent(name)
        var code: SecStaticCode?
        guard url.standardizedFileURL.path == url.resolvingSymlinksInPath().path,
          SecStaticCodeCreateWithPath(url as CFURL, flags, &code) == errSecSuccess, let code,
          SecStaticCodeCheckValidity(code, flags, requirement) == errSecSuccess
        else { continue }
        return url
      }
    }
    throw StudioError(
      "Couldn’t verify Codex in Applications. Install the signed desktop app or open the game folder manually."
    )
  }
}

extension Project {
  // Desktop Codex registers as a macOS folder viewer. Open the saved folder
  // explicitly, without sending a prompt or starting an Ask Codex session.
  func codexFolder() throws -> URL {
    try ensureStudio(!inspection, "Open a standalone game to use Codex.")
    try ensureStudio(!busy && !dirty, "Save the game and finish any active command first.")
    try verifyDisk()
    return root
  }

  func openInCodex() {
    Task {
      do {
        _ = try codexFolder()
        let app = try await Task.detached {
          try CodexDesktop.resolve(in: [
            URL(fileURLWithPath: "/Applications"),
            FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Applications"),
          ])
        }.value
        let folder = try codexFolder()
        _ = try await NSWorkspace.shared.open(
          [folder], withApplicationAt: app, configuration: .init())
        status = "Opened \(name) in Codex. Reopen this project after editing it there."
      } catch {
        let alert = NSAlert(error: error)
        alert.addButton(withTitle: "OK")
        alert.addButton(withTitle: "Show in Finder")
        if alert.runModal() == .alertSecondButtonReturn {
          NSWorkspace.shared.activateFileViewerSelecting([root])
        }
      }
    }
  }
}
