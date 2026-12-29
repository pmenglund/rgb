// SPDX-License-Identifier: MIT
import SwiftUI

struct SourceView: View {
  @ObservedObject var project: Project
  private var isRuleSource: Bool {
    project.linked
      || (project.canTestRules
        && (project.source == rulesFile || project.source == interactionFile))
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Picker("Source", selection: $project.source) {
        ForEach(project.rust, id: \.self) { Text($0).tag($0) }
      }
      if let link = project.selectedLink, link.file == project.source {
        Text(link.symbol).font(.headline)
        let lines = project.text(link.file).components(separatedBy: "\n")
        let line =
          isRuleSource
          ? (try? ruleRange(lines, anchor: link.anchor))?.lowerBound
          : lines.firstIndex(where: { $0.contains(link.anchor) })
        if let line {
          Text("Line \(line+1) · \(link.anchor)").font(.body.monospaced()).textSelection(.enabled)
        } else if isRuleSource {
          Text("Cannot locate a unique rule. Check the function in the source below.")
        }
      }
      if isRuleSource {
        RuleSourceEditor(project: project).id(project.source)
      } else {
        TextEditor(
          text: Binding(
            get: { project.text(project.source) },
            set: { project.edit(Data($0.utf8), file: project.source) })
        )
        .font(.system(size: 14 * project.zoom, design: .monospaced))
        .disableAutocorrection(true)
        .id(project.source)
      }
    }.padding()
  }
}

struct OpenInCodexButton: View {
  @ObservedObject var project: Project
  var body: some View {
    if !project.inspection {
      Button("Open in Codex", systemImage: "arrow.up.forward.app") { project.openInCodex() }
        .disabled(project.busy)
        .help("Open the saved game folder in desktop Codex. No prompt is sent.")
    }
  }
}

struct Workspace: View {
  @ObservedObject var project: Project
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        if !project.inspection {
          Button(project.runTitle("Play"), systemImage: "play.fill") {
            project.command(["play"], saveFirst: true)
          }.buttonStyle(
            .borderedProminent
          ).disabled(project.busy)
          Button(project.runTitle("Play & Inspect"), systemImage: "scope") {
            project.command(["play", "--inspect"], saveFirst: true)
          }
          .disabled(project.busy)
          .help("Pause with ⌘P in Pocket. Click the picture or choose Inspect Frame with ⌘J.")
          Button(project.runTitle("Test"), systemImage: "checkmark.circle") {
            project.command(["test"], saveFirst: true)
          }.disabled(
            project.busy)
        }
        if let running = project.runningCommand { Button("Cancel") { running.stop() } }
        Button("Save", systemImage: "square.and.arrow.down") {
          project.handle { try project.save() }
        }.disabled(!project.dirty || project.busy)
        Button("Undo", systemImage: "arrow.uturn.backward") { project.undo() }.disabled(
          project.undos.isEmpty)
        Button("Redo", systemImage: "arrow.uturn.forward") { project.undo(true) }.disabled(
          project.redos.isEmpty)
        Spacer()
        if project.section == .code {
          Button("Ask Codex", systemImage: "bubble.left") { project.propose() }
        }
      }.padding(10)
      Divider()
      if project.linked {
        LibraryWorkspace(p: project)
      } else {
        HSplitView {
          VStack(alignment: .leading, spacing: 12) {
            Label(project.name, systemImage: "shippingbox.fill").font(.headline).lineLimit(1)
            OpenInCodexButton(project: project)
            if project.hasRules {
              Button("Rust Rules", systemImage: "function") {
                project.showRule()
              }
            }
            if project.canConvert {
              Button("Enable Objects in a Copy…") { project.offerConversion() }
            } else if project.files[worldFile] != nil {
              Text("For reusable objects, choose New Game From Template → Objects.").font(.caption)
            }
            Text("PROJECT").font(.caption.bold()).foregroundStyle(.secondary)
            ForEach(Section.allCases) { choice in
              Button {
                project.section = choice
              } label: {
                Label(choice.rawValue, systemImage: choice.icon).frame(
                  maxWidth: .infinity, alignment: .leading
                )
                .padding(8).background(
                  choice == project.section ? Color.accentColor.opacity(0.16) : .clear,
                  in: RoundedRectangle(cornerRadius: 6))
              }.buttonStyle(.plain)
                .disabled(
                  (choice == .room || (choice == .art && project.metasprite == nil))
                    && project.files[project.mapFile] == nil)
            }
            Divider()
            Text("SOURCE").font(.caption.bold()).foregroundStyle(.secondary)
            ForEach(project.rust, id: \.self) { file in
              Button {
                project.source = file
                project.section = .code
              } label: {
                HStack {
                  Label(URL(fileURLWithPath: file).lastPathComponent, systemImage: "doc.plaintext")
                  if project.files[file] != project.saved[file] {
                    Circle().frame(width: 6, height: 6)
                  }
                }
              }.buttonStyle(.plain)
            }
            Spacer()
            Slider(value: $project.zoom, in: 0.75...2.5).accessibilityLabel("Zoom")
          }.padding().frame(minWidth: 160, idealWidth: 195, maxWidth: 245)
          Group {
            switch project.section {
            case .room: MapCanvas(project: project)
            case .art: ArtCanvas(project: project)
            case .code: SourceView(project: project)
            case .budget: BudgetView(p: project)
            }
          }.frame(minWidth: 440, maxWidth: .infinity, maxHeight: .infinity)
          ScrollView {
            VStack(alignment: .leading, spacing: 12) {
              Text("Inspector").font(.title3.bold())
              if project.canTestRules { RuleChecks(project: project) }
              ItemInspector(project: project)
              if let packet = project.captured, let image = packet.capture.image {
                Text("Pocket · Frame \(packet.capture.state.frame)")
                Image(decorative: image, scale: 1).interpolation(.none).resizable().aspectRatio(
                  contentMode: .fit)
                Text("Build " + packet.capture.state.rom.prefix(10)).font(.caption.monospaced())
                Text(packet.selection.capitalized)
              }
              if project.section == .code {
                if project.source == rulesFile && project.hasRules {
                  Text("Shared interactions").font(.headline)
                  Text(
                    "Edit the condition or response here. Change individual lamps and dialogue in Rooms."
                  )
                  if let selection = project.ruleSelection {
                    Text(selection.route ?? selection.title).font(.callout.bold())
                    Text(selection.fields.summary(selection.actor.kind)).font(.callout)
                  }
                  DisclosureGroup("Rule API") {
                    Text(RuleFunction.guide).font(.callout.monospaced()).textSelection(.enabled)
                      .fixedSize(horizontal: false, vertical: true)
                  }
                }
                Text("FUNCTIONS").font(.caption.bold()).foregroundStyle(.secondary)
                ForEach(
                  Array(
                    project.text(project.source).components(separatedBy: "\n").enumerated().filter {
                      $0.element.contains("fn ")
                    }), id: \.offset
                ) { pair in
                  let symbol = pair.element.trimmingCharacters(in: .whitespaces)
                  Button(symbol) {
                    project.selectedLink = SourceLink(
                      file: project.source, symbol: symbol, anchor: symbol)
                  }.buttonStyle(.link)
                }
              }
              Text(project.source).font(.caption.monospaced()).textSelection(.enabled)
            }.padding().frame(maxWidth: .infinity, alignment: .leading)
          }.frame(minWidth: 220, idealWidth: 270, maxWidth: 370)
        }
      }
      Divider()
      HStack {
        if project.busy { ProgressView().controlSize(.small) }
        Text(project.status.isEmpty ? "Ready" : project.status).lineLimit(3).textSelection(.enabled)
        Spacer()
        if !project.buildLog.isEmpty { Button("Diagnostics") { project.showLog = true } }
        if let message = project.draftError {
          Label("Recovery unavailable", systemImage: "exclamationmark.triangle")
            .foregroundStyle(.orange).help(message)
        }
        Text(project.dirty ? "Unsaved changes" : "Saved").foregroundStyle(.secondary)
      }.padding(10)
    }.frame(minWidth: 900, minHeight: 570)
      .sheet(isPresented: $project.showLog) {
        VStack(alignment: .leading) {
          ScrollView {
            Text(verbatim: project.buildLog).font(.body.monospaced()).textSelection(.enabled)
          }
          Button("Close") { project.showLog = false }
        }.padding().frame(width: 630, height: 440)
      }
      .sheet(item: $project.pending) { ReviewPane(project: project, change: $0) }
      .sheet(item: $project.evidence) { AskView(evidence: $0) }
  }
}

// TextEditor has no selection binding on macOS 14. Keep the full draft editable,
// and jump only on an explicit navigation request, never on each keystroke.
struct RuleSourceEditor: NSViewRepresentable {
  @ObservedObject var project: Project

  @MainActor final class Coordinator: NSObject, NSTextViewDelegate {
    let project: Project
    private var lastJump: UInt64?

    private let file: String

    init(_ project: Project) {
      self.project = project
      self.file = project.source
    }

    func textDidChange(_ notification: Notification) {
      guard let view = notification.object as? NSTextView else { return }
      project.edit(Data(view.string.utf8), file: file)
    }

    func update(_ view: NSTextView) {
      let text = project.text(file)
      if view.string != text { view.string = text }
      let font = NSFont.monospacedSystemFont(ofSize: 14 * project.zoom, weight: .regular)
      if view.font != font { view.font = font }
      guard lastJump != project.sourceJump else { return }
      lastJump = project.sourceJump
      guard let link = project.selectedLink, link.file == file else { return }
      let lines = text.components(separatedBy: "\n")
      let matches = lines.indices.filter { lines[$0].contains(link.anchor) }
      guard matches.count == 1, let n = matches.first else { return }
      if link.anchor.hasPrefix("fn ") && (try? ruleRange(lines, anchor: link.anchor)) == nil {
        return
      }
      let line = lines[n]
      let start = lines[..<n].reduce(0) { $0 + $1.utf16.count + 1 }
      var name = (line as NSString).range(of: link.anchor)
      name.location += start
      view.setSelectedRange(name)
      view.scrollRangeToVisible(name)
    }
  }

  func makeCoordinator() -> Coordinator { Coordinator(project) }

  func makeNSView(context: Context) -> NSScrollView {
    let scroll = NSTextView.scrollableTextView()
    let view = scroll.documentView as! NSTextView
    view.isRichText = false
    view.isAutomaticQuoteSubstitutionEnabled = false
    view.isAutomaticDashSubstitutionEnabled = false
    view.isAutomaticSpellingCorrectionEnabled = false
    view.isAutomaticTextReplacementEnabled = false
    view.setAccessibilityLabel("Rust source, \(project.source)")
    view.delegate = context.coordinator
    return scroll
  }

  func updateNSView(_ scroll: NSScrollView, context: Context) {
    if let view = scroll.documentView as? NSTextView { context.coordinator.update(view) }
  }
}
