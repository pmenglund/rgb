// SPDX-License-Identifier: MIT
import SwiftUI

struct SourceView: View {
    @ObservedObject var project:Project
    var body: some View {
        VStack(alignment:.leading,spacing:10) {
            Picker("Source",selection:$project.source) {
                ForEach(project.rust,id:\.self) { Text($0).tag($0) }
            }
            if let link = project.selectedLink, link.file == project.source {
                Text(link.symbol).font(.headline)
                if let line = project.text(link.file).components(separatedBy:"\n").firstIndex(where:{$0.contains(link.anchor)}) {
                    Text("Line \(line+1) · \(link.anchor)").font(.body.monospaced()).textSelection(.enabled)
                }
            }
            TextEditor(text:Binding(get:{project.text(project.source)},set:{project.edit(Data($0.utf8),file:project.source)}))
                .font(.system(size:14*project.zoom,design:.monospaced))
                .disableAutocorrection(true)
                .id(project.source)
        }.padding()
    }
}

struct Workspace: View {
    @ObservedObject var project:Project
    var body: some View {
        VStack(spacing:0) {
            HStack {
                if !project.inspection {
                    Button("Play",systemImage:"play.fill") { project.command(["play"]) }.buttonStyle(.borderedProminent).disabled(project.busy)
                    Button("Test",systemImage:"checkmark.circle") { project.command(["test"]) }.disabled(project.busy)
                }
                Button("Save",systemImage:"square.and.arrow.down") { project.handle { try project.save() } }.disabled(!project.dirty)
                Button("Undo",systemImage:"arrow.uturn.backward") { project.undo() }.disabled(project.undos.isEmpty)
                Button("Redo",systemImage:"arrow.uturn.forward") { project.undo(true) }.disabled(project.redos.isEmpty)
                Spacer()
                if project.section == .code {
                    Button("Ask Codex",systemImage:"bubble.left") { project.propose() }
                }
            }.padding(10)
            Divider()
            HSplitView {
                VStack(alignment:.leading,spacing:12) {
                    Label(project.name,systemImage:"shippingbox.fill").font(.headline).lineLimit(1)
                    Text("PROJECT").font(.caption.bold()).foregroundStyle(.secondary)
                    ForEach(Section.allCases) { choice in
                        Button { project.section = choice } label: {
                            Label(choice.rawValue,systemImage:choice.icon).frame(maxWidth:.infinity,alignment:.leading)
                                .padding(8).background(choice == project.section ? Color.accentColor.opacity(0.16) : .clear,in:RoundedRectangle(cornerRadius:6))
                        }.buttonStyle(.plain)
                        .disabled((choice == .room || choice == .art) && project.files[project.mapFile] == nil)
                    }
                    Divider()
                    Text("SOURCE").font(.caption.bold()).foregroundStyle(.secondary)
                    ForEach(project.rust,id:\.self) { file in
                        Button { project.source = file; project.section = .code } label: {
                            HStack {
                                Label(URL(fileURLWithPath:file).lastPathComponent,systemImage:"doc.plaintext")
                                if project.files[file] != project.saved[file] { Circle().frame(width:6,height:6) }
                            }
                        }.buttonStyle(.plain)
                    }
                    Spacer()
                    Slider(value:$project.zoom,in:0.75...2.5).accessibilityLabel("Zoom")
                }.padding().frame(minWidth:160,idealWidth:195,maxWidth:245)
                Group {
                    switch project.section {
                    case .room: MapCanvas(project:project)
                    case .art: ArtCanvas(project:project)
                    case .code: SourceView(project:project)
                    case .budget: Text(project.buildLog.isEmpty ? "No measurements for this build" : project.buildLog)
                    }
                }.frame(minWidth:440,maxWidth:.infinity,maxHeight:.infinity)
                ScrollView {
                    VStack(alignment:.leading,spacing:12) {
                        Text("Inspector").font(.title3.bold())
                        ItemInspector(project:project)
                        if let packet = project.captured, let image = packet.capture.image {
                            Text("Pocket · Frame \(packet.capture.state.frame)")
                            Image(decorative:image,scale:1).interpolation(.none).resizable().aspectRatio(contentMode:.fit)
                            Text("Build "+packet.capture.state.rom.prefix(10)).font(.caption.monospaced())
                            Text(packet.selection.capitalized)
                        }
                        if project.section == .code {
                            Text("FUNCTIONS").font(.caption.bold()).foregroundStyle(.secondary)
                            ForEach(Array(project.text(project.source).components(separatedBy:"\n").enumerated().filter{$0.element.contains("fn ")}),id:\.offset) { pair in
                                let symbol = pair.element.trimmingCharacters(in:.whitespaces)
                                Button(symbol) {
                                    project.selectedLink = SourceLink(file:project.source,symbol:symbol,anchor:symbol)
                                }.buttonStyle(.link)
                            }
                        }
                        Text(project.source).font(.caption.monospaced()).textSelection(.enabled)
                    }.padding().frame(maxWidth:.infinity,alignment:.leading)
                }.frame(minWidth:220,idealWidth:270,maxWidth:370)
            }
            Divider()
            HStack {
                if project.busy { ProgressView().controlSize(.small) }
                Text(project.status.isEmpty ? "Ready" : project.status).lineLimit(3).textSelection(.enabled)
                Spacer()
                if !project.buildLog.isEmpty { Button("Diagnostics") {project.showLog=true} }
                Text(project.dirty ? "Unsaved changes" : "Saved").foregroundStyle(.secondary)
            }.padding(10)
        }.frame(minWidth:900,minHeight:570)
        .sheet(isPresented:$project.showLog) {
            VStack(alignment:.leading) {
                ScrollView { Text(verbatim:project.buildLog).font(.body.monospaced()).textSelection(.enabled) }
                Button("Close") { project.showLog=false }
            }.padding().frame(width:630,height:440)
        }
        .sheet(item:$project.pending) { ReviewPane(project:project,change:$0) }
        .sheet(item:$project.evidence) { AskView(evidence:$0) }
    }
}
