// SPDX-License-Identifier: MIT
import SwiftUI

struct LibraryWorkspace: View {
  @ObservedObject var p: Project
  var body: some View {
    HSplitView {
      LibraryNavigator(p: p).frame(minWidth: 205, idealWidth: 245, maxWidth: 285)
      VStack(spacing: 8) {
        HStack {
          Button("Back", systemImage: "chevron.backward") { p.back() }.disabled(
            p.nav.history.isEmpty)
          Spacer()
          Button("World", systemImage: "map") {
            p.showMap(.world)
          }
          Button("Room", systemImage: "square.grid.3x3") {
            p.showMap(.room)
          }
          Spacer()
          Slider(value: $p.zoom, in: 0.35...2.5).frame(width: 90).accessibilityLabel("Zoom")
        }.padding(.horizontal, 10)
        Divider()
        if let e = p.selection, e.audioAsset, p.section == .room {
          AudioWorkspace(p: p, entry: e).id(e.id)
        } else {
          switch p.section {
          case .room:
            switch p.nav.mode {
            case .room: LinkedRoom(p: p)
            case .world: WorldCanvas(p: p)
            case .dialogue: DialogueReview(p: p)
            case .editor:
              ScrollView {
                ObjectInspector(p: p).padding().frame(maxWidth: 490, alignment: .leading)
              }
            }
          case .art: SpriteWorkspace(p: p)
          case .code: SourceView(project: p)
          case .budget: BudgetView(p: p)
          }
        }
      }.padding(.vertical, 8).frame(minWidth: 410, maxWidth: .infinity, maxHeight: .infinity)
      ScrollViewReader { audioScroll in
        ScrollView {
          VStack(alignment: .leading, spacing: 12) {
            if p.canAdoptAudio {
              Button("Enable Audio in a Copy…") { p.offerConversion() }.disabled(p.dirty || p.busy)
            }
            if p.canTestRules { RuleChecks(project: p) }
            if let pin = p.nav.pinned, let e = p.index.entries[pin] {
              GroupBox {
                HStack {
                  Button(e.name) { p.reveal(pin) }.buttonStyle(.link)
                  Spacer()
                  Button("Unpin") { p.nav.pinned = nil }
                }
                if let a = p.index.placements[e.key]?.actor {
                  Text(
                    "\(a.x), \(a.y) · \(a.text ?? "") · \(a.interval.map{String($0)+" ticks"} ?? RuleFields.lamps(a.give ?? 0))"
                  )
                }
              } label: {
                Label("Pinned", systemImage: "pin")
              }
            }
            if let e = p.selection, e.audioAsset, p.section == .room {
              AudioUses(p: p, entry: e)
            } else if p.section == .budget {
              Label("Cartridge", systemImage: "memorychip").font(.headline)
              Text(p.name).bold()
              if let report = CartridgeReport.read(p.measurement) {
                Text(report.context)
              } else {
                Text("Measure the game to see ROM size, memory use and sprite limits.")
              }
              if p.dirty { Text("Unsaved changes").foregroundStyle(.secondary) }
            } else if p.nav.mode == .dialogue && p.section == .room {
              Label("Dialogue Review", systemImage: "text.bubble").font(.headline)
              Text("Select a conversation to edit its object.")
            } else if p.nav.mode != .editor || p.section != .room {
              ObjectInspector(p: p)
            } else {
              Text("Object editor").font(.headline)
              UseList(p: p)
            }
            if let capture = p.captured?.capture, p.audio != nil {
              AudioTrace(p: p, state: capture.state)
            }
            if let capture = p.captured?.capture, let image = capture.image {
              Divider()
              Text("Pocket · Frame \(capture.state.frame)").font(.headline)
              Image(decorative: image, scale: 1).interpolation(.none).resizable().aspectRatio(
                contentMode: .fit)
              if let power = p.index.org.observedFlags(capture.state) {
                if p.index.org.flagField == .flags {
                  let active = (0..<8).filter { power & (1 << $0) != 0 }.map {
                    p.index.org.label($0)
                  }
                  Text(
                    "Active flags · " + (active.isEmpty ? "None" : active.joined(separator: ", ")))
                } else {
                  Text("Observed lamps · " + RuleFields.lamps(UInt8(clamping: power)))
                }
              }
            }
          }.padding(12).frame(maxWidth: .infinity, alignment: .leading)
        }.onChange(of: p.nav.focusField) {
          if let field = p.nav.focusField, field.hasPrefix("audio-") {
            DispatchQueue.main.async { audioScroll.scrollTo(field, anchor: .center) }
          }
        }
      }.frame(minWidth: 235, idealWidth: 290, maxWidth: 335)
    }
  }
}

extension Project {
  func nameDialog(_ title: String, _ suggestion: String) -> String? {
    let a = NSAlert()
    a.messageText = title
    let t = NSTextField(string: suggestion)
    t.frame = NSRect(x: 0, y: 0, width: 270, height: 24)
    a.accessoryView = t
    a.addButton(withTitle: "OK")
    a.addButton(withTitle: "Cancel")
    a.window.initialFirstResponder = t
    guard a.runModal() == .alertFirstButtonReturn else { return nil }
    return t.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
  }
  func addFolder(_ group: String, _ parent: String) {
    guard let name = nameDialog("New Folder in " + group, "Untitled") else { return }
    let id = UUID().uuidString
    handle {
      try organize("New Folder") {
        $0.folders.append(.init(id: id, section: group, name: name, parent: parent))
      }
      reveal("folder:" + id)
      nav.expanded.insert("folder:" + id)
    }
  }
  func addItem(_ kind: String, _ parent: String) {
    let id = UUID().uuidString
    let label = kind == "enemy" ? "Sentry" : RuleFields.name(kind)
    guard let name = nameDialog("New " + label, label) else { return }
    let frames = ["enemy": 36, "pickup": 12, "door": 8, "npc": 14, "switch": 10, "beacon": 16]
    let role = kind == "enemy" ? "enemy" : "tiles"
    guard
      let s = world?.sprites?.first(where: { $0.tile == frames[kind] })
        ?? world?.sprites?.first(where: { $0.role == role })
    else {
      status = "Import a compatible sprite first."
      return
    }
    let fields: [String: Any] =
      kind == "enemy"
      ? ["interval": 16]
      : ["need": 0, "give": ["pickup", "switch"].contains(kind) ? 1 : 0, "text": "", "locked": ""]
    let item: [String: Any] = [
      "name": name, "kind": kind, "id": id, "sprite": s.id, "defaults": fields,
    ]
    performLibrary(
      "Create " + name, "create", ["item": item], file: ("object:" + id, parent),
      select: "object:" + id)
  }
  func duplicate(_ e: LibraryEntry) {
    if e.audioAsset {
      newAudio(e.group, index.entries[e.parent]?.key ?? "", copy: e)
      return
    }
    if e.kind == "instance", let use = index.placements[e.key] {
      if let reason = placementBlock {
        status = reason
        return
      }
      nav.placement = use.actor.definition
      nav.tool = .place
      nav.mode = .room
      section = .room
      nav.copyID = use.id

      return
    }
    guard let name = nameDialog("Duplicate " + e.name, e.name + " copy") else { return }
    let id = UUID().uuidString
    let parent = index.entries[e.parent]?.key ?? ""
    if e.kind == "picture" {
      handle {
        guard let picture = index.pictures[e.id] else { throw StudioError("Select a sprite.") }
        try newPicture(name, picture.width, picture.height, parent, copying: picture)
      }
    } else if e.kind == "room", let roomID = Int(e.key), let next = world?.nextID {
      let key = "room:\(next)"
      performLibrary(
        "Duplicate Room", "room", ["copy": roomID, "name": name, "id": id], file: (key, parent),
        select: key)
    } else {
      performLibrary(
        "Duplicate Object", "duplicate", ["name": name, "id": e.key, "newID": id],
        file: ("object:" + id, parent), select: "object:" + id)
    }
  }
  func modifyEntry(_ e: LibraryEntry, name: String?) {
    handle {
      if e.audioAsset {
        try modifyAudio(e, name)
        return
      }
      if e.folder {
        try organize(name == nil ? "Remove Folder" : "Rename Folder") { org in
          guard let i = org.folders.firstIndex(where: { $0.id == e.key }) else {
            throw StudioError("Missing folder.")
          }
          if let name { org.folders[i].name = name } else { try org.remove(e.key) }
        }
      } else if e.kind == "picture" {
        try modifyPicture(e, name)
      } else if e.kind == "flag", let name {
        try ensureStudio(!name.isEmpty && name.count <= 64, "Use a short variable name.")
        try organize("Name lamp") { $0.labels[e.key] = name }
      } else if e.kind == "instance" {
        pending = try libraryChange(
          "Remove " + e.name, "remove", ["id": e.key], details: "Only this placement is removed.")
      } else {
        let keys = [
          "room": "rooms", "object": "definitions", "sprite": "sprites", "sheet": "sheets",
        ]
        guard let collection = keys[e.kind] else { return }
        var args: [String: Any] = ["id": e.key, "collection": collection]
        if let n = Int(e.key), e.kind == "room" { args["id"] = n }
        if let name {
          args["name"] = name
          try apply(libraryChange("Rename " + e.name, "rename", args))
        } else {
          if let reason = index.deletionBlocks[e.id] {
            reveal(e.id)
            status = reason
            return
          }
          let c = try libraryChange("Delete " + e.name, "delete", args)
          var org = try librarySettings()
          org.membership.removeValue(forKey: e.id)
          if e.kind == "room" {
            org.positions.removeValue(forKey: e.key)
            org.roomSizes?.removeValue(forKey: e.key)
          }
          guard let authored = c.after[worldFile] else {
            throw StudioError("Missing linked world.")
          }
          var changes = [worldFile: authored, settingsFile: try settingsData(nil, org)]
          if let audio = c.after[audioFile] { changes[audioFile] = audio }
          var combined = try change(c.title, changes)
          combined.scope = c.scope
          pending = combined
        }
      }
    }
  }
}

struct LibraryNavigator: View {
  @ObservedObject var p: Project
  @State private var renaming = ""
  @State private var name = ""
  @FocusState private var focus: String?
  @State private var importer: SheetInput?
  @State private var creationRequest: CreationRequest?
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      OpenInCodexButton(project: p)
      TextField("Search project", text: $p.nav.search)
        .onKeyPress(.downArrow) {
          if let key = LibraryIndex.groups.flatMap({ p.index.rows($0, p.nav) }).first?.0.id {
            focus = key
            p.nav.reveal = key
          }
          return .handled
        }.textFieldStyle(.roundedBorder)
        .onExitCommand { p.nav.search = "" }.onSubmit {
          if let key = LibraryIndex.groups.flatMap({ p.index.rows($0, p.nav) }).first?.0.id {
            p.choose(key, open: true)
            focus = key
          }
        }
      ScrollViewReader { proxy in
        ScrollView {
          LazyVStack(alignment: .leading, spacing: 2, pinnedViews: [.sectionHeaders]) {
            ForEach(
              LibraryIndex.groups.filter { p.audio != nil || !["Sounds", "Music"].contains($0) },
              id: \.self
            ) { group in
              let rows = p.index.rows(group, p.nav)
              if visible(group) {
                SwiftUI.Section {
                  ForEach(rows, id: \.0.id) { e, depth in row(e, depth).id(e.id) }
                } header: {
                  header(group).id(group).background(Color(nsColor: .windowBackgroundColor))
                }
              }
            }
            if !p.nav.search.isEmpty && !LibraryIndex.groups.contains(where: visible) {
              Text("No matches").foregroundStyle(.secondary)
              Button("Clear Search") { p.nav.search = "" }.buttonStyle(.link)
            }
          }.scrollTargetLayout()
        }.scrollPosition(
          id: Binding(
            get: { p.nav.search.isEmpty ? p.nav.top : nil },
            set: { value in
              guard let value, p.nav.search.isEmpty else { return }
              p.nav.top = value
              if let e = p.index.entries[value], !p.nav.isClosed(e.group) {
                p.nav.scroll[e.group] = value
              }
            })
        )
        .onChange(of: p.nav.search) { _, query in
          p.nav.filteredClosed = []
          if query.isEmpty, let id = p.nav.top { proxy.scrollTo(id, anchor: .top) }
        }
        .onChange(of: p.nav.reveal, initial: true) { _, id in
          guard let id else { return }
          proxy.scrollTo(id)
          p.nav.reveal = nil
        }
      }
      Spacer(minLength: 0)
      Divider()
      Button("Dialogue Review", systemImage: "text.bubble") {
        p.choose("workspace:dialogue")
      }
      Button("Cartridge", systemImage: "memorychip") { p.choose("workspace:budget") }
    }.buttonStyle(.plain).padding(9).background(.quaternary.opacity(0.35))
      .sheet(item: $creationRequest) { NewAsset(p: p, request: $0) }
      .sheet(item: $importer) { SheetEditor(p: p, input: $0) }
      .onExitCommand { p.nav.search = "" }
      .onChange(of: p.nav.scroll) { p.nav.remember(p.root) }
      .onChange(of: p.zoom) {
        UserDefaults.standard.set(p.zoom, forKey: LibraryNavigation.key(p.root) + ".zoom")
      }
  }
  func visible(_ group: String) -> Bool {
    p.nav.search.isEmpty
      || p.index.entries.values.contains {
        $0.group == group && p.index.matches($0, p.nav.search)
      }
  }
  func toggle(_ key: String, _ open: Bool? = nil) {
    p.nav.disclose(key, open)
    if p.nav.search.isEmpty { p.nav.remember(p.root) }
  }
  func navigate(_ key: String, _ press: KeyPress) -> KeyPress.Result {
    let visible = LibraryIndex.groups.flatMap { group -> [String] in
      let ids = p.index.rows(group, p.nav).map { $0.0.id }
      return self.visible(group) ? [group] + ids : []
    }
    switch press.key {
    case .upArrow, .downArrow:
      if let n = visible.firstIndex(of: key) {
        let next = n + (press.key == .downArrow ? 1 : -1)
        if visible.indices.contains(next) {
          focus = visible[next]
          p.nav.reveal = visible[next]
        }
      }
    case .leftArrow, .rightArrow: toggle(key, press.key == .rightArrow)
    case .escape: p.nav.search = ""
    case .space, .return:
      if LibraryIndex.groups.contains(key) || p.index.entries[key]?.folder == true
        || p.index.entries[key]?.kind == "bank"
      {
        toggle(key)
      } else {
        p.choose(key, open: press.key == .return)
      }
    default: return .ignored
    }
    return .handled
  }
  func receive(_ values: [String], _ group: String, _ parent: String) -> Bool {
    let ids = Set(values.flatMap { $0.split(separator: "\n").map(String.init) })
    guard !ids.isEmpty && ids.allSatisfy({ p.index.entries[$0] != nil }) else { return false }
    p.handle { try p.fileEntries(ids, group: group, parent: parent) }
    return true
  }
  func header(_ group: String) -> some View {
    let closed = p.nav.isClosed(group)
    let count = p.index.counts[group] ?? 0
    let dest = p.selection.flatMap { $0.group == group && $0.folder ? $0.key : nil } ?? ""
    return HStack(spacing: 6) {
      Button {
        toggle(group)
        focus = group
      } label: {
        HStack {
          Image(systemName: closed ? "chevron.right" : "chevron.down").frame(width: 12)
          Text(group).font(.headline)
          Text("\(count)").font(.caption.monospacedDigit()).foregroundStyle(.secondary)
          Spacer()
        }.contentShape(Rectangle())
      }.focused($focus, equals: group).accessibilityValue(closed ? "Collapsed" : "Expanded")
        .onKeyPress { navigate(group, $0) }
        .accessibilityAction(named: closed ? "Expand" : "Collapse") { toggle(group) }
      Menu {
        creation(group, dest)
      } label: {
        Image(systemName: "plus")
      }.menuStyle(.borderlessButton)
        .menuIndicator(.hidden).frame(width: 22).accessibilityLabel("Add to " + group)
    }.padding(.vertical, 3).dropDestination(for: String.self) { values, _ in
      receive(values, group, "")
    }
  }
  @ViewBuilder func creation(_ group: String, _ parent: String) -> some View {
    if group == "Sounds" || group == "Music" {
      Button(group == "Sounds" ? "New Sound…" : "New Song…") { p.newAudio(group, parent) }
    }
    if group == "Sprites" || group == "Rooms" {
      let room = group == "Rooms"
      if !room {
        Button("New Game Sprite…") {
          creationRequest = CreationRequest(room: false, parent: parent, gameSprite: true)
        }
      }
      Button(room ? "New Room…" : "New Drawing…") {
        creationRequest = CreationRequest(room: room, parent: parent)
      }
      if !room {
        Button("Import PNG Sheet…") { p.handle { importer = try SheetInput.pick(parent: parent) } }
      }
      Divider()
    }
    Button("New Folder…") { p.addFolder(group, parent) }
    if !parent.isEmpty { Button("New Folder at Root…") { p.addFolder(group, "") } }
    if group == "Objects" {
      ForEach(["pickup", "enemy", "door", "switch", "npc", "beacon"], id: \.self) { kind in
        Button(kind == "enemy" ? "Sentry" : RuleFields.name(kind)) { p.addItem(kind, parent) }
      }
    }
  }
  func thumbnail(_ e: LibraryEntry) -> SpriteImage? {
    if let picture = p.index.pictures[e.id] {
      return SpriteImage(colors: picture.shades, columns: picture.width)
    }
    return e.artIndex.flatMap { p.tileImage($0) }
  }

  @ViewBuilder func row(_ e: LibraryEntry, _ depth: Int) -> some View {
    let opened = p.nav.expanded.contains(e.id)
    let branch = p.nav.search.isEmpty && (e.folder || p.index.children[e.id] != nil)
    let selected = p.nav.peers.contains(e.id) || p.nav.selected == e.id
    HStack(spacing: 5) {
      if branch {
        Button {
          toggle(e.id)
        } label: {
          Image(systemName: opened ? "chevron.down" : "chevron.right").font(.caption)
        }.frame(width: 12)
          .accessibilityLabel((opened ? "Collapse " : "Expand ") + e.name)
      } else {
        Color.clear.frame(width: 12, height: 1)
      }
      if let image = thumbnail(e) {
        // Keep a 16-pixel pose on whole points inside the existing 18-point slot.
        image.padding(image.columns == 16 ? 1 : 0).frame(width: 18, height: 18)
      } else {
        Image(systemName: e.icon).foregroundStyle(.secondary).frame(width: 18)
      }
      if renaming == e.id {
        TextField("Name", text: $name).onSubmit {
          p.modifyEntry(e, name: name)
          renaming = ""
        }.onExitCommand { renaming = "" }
      } else {
        VStack(alignment: .leading, spacing: 2) {
          Text(e.name).lineLimit(1)
          if !p.nav.search.isEmpty {
            Text(
              [p.index.paths[e.id] ?? "", e.source].filter { !$0.isEmpty }.joined(separator: " · ")
            ).font(.caption2).foregroundStyle(.secondary)
          }
        }
        Spacer(minLength: 0)
        Text(e.folder ? "\(e.count)" : e.hint).font(.caption2.monospacedDigit()).foregroundStyle(
          .secondary)
      }
    }.padding(.leading, CGFloat(depth) * 12).padding(.vertical, 3).padding(.horizontal, 4)
      .background(
        selected ? Color.accentColor.opacity(0.22) : .clear, in: RoundedRectangle(cornerRadius: 5)
      )
      .contentShape(Rectangle()).focusable(renaming != e.id).focused($focus, equals: e.id)
      .accessibilityElement(children: .combine).accessibilityLabel(e.name + " " + e.hint)
      .onKeyPress { key in
        if key.key == .delete
          && !["flag", "file", "handler", "pose", "frame", "bank"].contains(e.kind)
        {
          p.modifyEntry(e, name: nil)
          return .handled
        }
        if key.modifiers.contains(.command), key.characters == "d",
          ["object", "room", "instance", "picture", "sound", "song"].contains(e.kind)
        {
          p.duplicate(e)
          return .handled
        }
        if key.modifiers.contains(.command), key.key == .return,
          !["handler", "file", "instance", "pose", "frame", "bank"].contains(e.kind)
        {
          name = e.name
          renaming = e.id
          return .handled
        }
        return navigate(e.id, key)
      }
      .accessibilityAction {
        if e.folder || e.kind == "bank" { toggle(e.id) } else { p.choose(e.id, open: true) }
      }
      .onTapGesture(count: 2) {
        if e.folder || e.kind == "bank" { toggle(e.id) } else { p.choose(e.id, open: true) }
      }
      .onTapGesture {
        focus = e.id
        if e.kind == "bank" {
          toggle(e.id)
          return
        }
        if NSEvent.modifierFlags.contains(.command), p.selection?.group == e.group {
          if p.nav.peers.contains(e.id) {
            p.nav.peers.remove(e.id)
          } else {
            p.nav.peers.insert(e.id)
          }
        } else {
          p.choose(e.id)
        }
      }
      .draggable((selected ? p.nav.peers : [e.id]).sorted().joined(separator: "\n"))
      .dropDestination(for: String.self) { items, _ in e.folder && receive(items, e.group, e.key) }
      .contextMenu { actions(e) }
  }
  @ViewBuilder func actions(_ e: LibraryEntry) -> some View {
    if e.folder { creation(e.group, e.key) }
    if e.movable {
      Menu("Move to…") {
        Button(e.group + " root") { move(e, "") }
        ForEach(p.index.org.folders.filter { $0.section == e.group && $0.id != e.key }) { f in
          Button(p.index.paths["folder:" + f.id] ?? f.name) { move(e, f.id) }
        }
      }
      if ["sprite", "handler"].contains(e.kind) {
        Button(e.kind == "sprite" ? "Return to Sheet" : "Return to File") { move(e, nil) }
      }
    }
    if !["handler", "file", "instance", "pose", "frame", "bank"].contains(e.kind) {
      Button("Rename") {
        name = e.name
        renaming = e.id
      }
    }
    if ["room", "object", "instance", "picture", "sound", "song"].contains(e.kind) {
      Button("Duplicate") { p.duplicate(e) }
    }
    if let reason = p.index.deletionBlocks[e.id] {
      Button("Show Uses") {
        p.reveal(e.id)
        p.status = reason
      }
    } else if !["flag", "file", "handler", "pose", "frame", "bank"].contains(e.kind) {
      Button(e.folder ? "Remove Folder" : "Delete", role: .destructive) {
        p.modifyEntry(e, name: nil)
      }
    }
  }
  func move(_ e: LibraryEntry, _ parent: String?) {
    p.handle {
      try p.fileEntries(
        p.nav.peers.contains(e.id) ? p.nav.peers : [e.id], group: e.group, parent: parent)
    }
  }
}
