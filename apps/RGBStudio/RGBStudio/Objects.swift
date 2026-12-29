// SPDX-License-Identifier: MIT
import SwiftUI

extension Project {
  func usage(_ sprite: NamedSprite) -> String {
    guard let w = world else { return "" }
    let definitions = (w.definitions ?? []).filter { $0.sprite == sprite.id }
    let placements = definitions.reduce(0) {
      $0 + ($1.kind == "player" ? w.rooms.count : index.uses[$1.id]?.count ?? 0)
    }
    let terrain = index.terrainUses[sprite.id]?.values.reduce(0, +) ?? 0
    return
      "\(definitions.map(\.name).joined(separator:", ")) · \(placements) placements · \(terrain) terrain cells"
  }
  func fieldChange(
    _ d: ObjectDefinition, _ use: Placement?, _ action: String, _ fields: [String: Any],
    recipients: [String]? = nil
  ) throws -> ChangeSet {
    let ids = recipients ?? [use?.id ?? d.id]
    let uses = index.uses[d.id] ?? []
    let inherited = uses.filter { u in fields.keys.contains { u.actor.overrides?.values[$0] == nil }
    }
    let shared = ["defaults", "promote"].contains(action)
    var details = fields.sorted { $0.key < $1.key }.map { key, v in
      let value = action == "reset" ? d.defaults.values[key] ?? "" : v
      return "\(key) → \(value)"
    }.joined(separator: "\n")
    if shared {
      details +=
        "\n\(inherited.count) instance(s) change · \(uses.count-inherited.count) keep overrides\n"
        + inherited.map(\.label).joined(separator: "\n")
    } else {
      details += "\n" + ids.compactMap { index.placements[$0]?.label }.joined(separator: "\n")
    }
    return try libraryChange(
      shared ? "Object Defaults · " + d.name : "This Instance · " + d.name, action,
      ["ids": ids, "values": fields], details: details)
  }
  func askDefaults(_ d: ObjectDefinition, _ field: String) {
    handle {
      let rev = revision
      let key = nav.selected
      guard let value = d.defaults.values[field] else { return }
      var e = Evidence(
        title: "Object Defaults · " + d.name,
        facts:
          "\(field) = \(value). Only this field on \(d.kind) is editable. \(index.uses[d.id]?.count ?? 0) linked placements."
      )
      e.change =
        "Return one JSON object containing only \(field). Use an integer for masks or ticks and uppercase text for dialogue."
      e.receive = { [weak self] response in
        guard let self else { return }
        guard rev == revision, key == nav.selected,
          let values = try JSONSerialization.jsonObject(with: Data(response.utf8))
            as? [String: Any], values.count == 1, values[field] != nil
        else { throw StudioError("Expected only the selected field on the current object.") }
        pending = try fieldChange(d, nil, "defaults", values)
      }
      evidence = withBudget(e)
    }
  }
  func code(_ symbol: String) {
    guard let id = index.handlers.first(where: { $0.value.symbol == symbol })?.key else {
      status = "Missing or ambiguous handler. Review the Rust file."
      return
    }
    reveal(id)
  }
}
struct UseList: View {
  @ObservedObject var p: Project
  var body: some View {
    if let d = p.definition {
      let uses = p.index.uses[d.id] ?? []
      DisclosureGroup("Show Uses · \(d.kind=="player" ? p.world?.rooms.count ?? 0:uses.count)") {
        if d.kind == "player" {
          ForEach(p.world?.rooms ?? [], id: \.id) { r in
            Button((r.name ?? "") + " · \(r.spawn ?? [])") { p.reveal("room:\(r.id ?? 0)") }
          }
        } else {
          ForEach(uses) { u in Button(u.label) { p.reveal("instance:" + u.id) } }
        }
      }.buttonStyle(.link)
    }
  }
}
struct ObjectInspector: View {
  @ObservedObject var p: Project
  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      if let e = p.selection {
        HStack {
          Label(e.name, systemImage: e.icon).font(.title3.bold())
          Spacer()
          Button("Pin", systemImage: "pin") { p.nav.pinned = e.id }.labelStyle(.iconOnly)
        }
        Text(p.index.paths[e.id] ?? "").font(.caption).foregroundStyle(.secondary)
        Button("Reveal in " + e.group) { p.reveal(e.id) }.buttonStyle(.link)
        if let d = p.definition {
          let use = p.selectedUse
          if let use {
            Text("This Instance").font(.headline)
            Button("Edit Object · " + d.name) { p.reveal("object:" + d.id) }
            LocationEditor(p: p, use: use)
            HStack {
              Button("Duplicate") { p.duplicate(e) }
              Button("Make Unique…") {
                if let name = p.nameDialog("New Object from Instance", d.name + " copy") {
                  p.performLibrary(
                    "Make Unique", "unique",
                    ["id": use.id, "newID": UUID().uuidString, "name": name])
                }
              }
            }
            Menu("Link to Object…") {
              ForEach(
                (p.world?.definitions ?? []).filter {
                  $0.kind == d.kind && $0.sprite == d.sprite && $0.id != d.id
                }
              ) { other in
                Button(other.name) {
                  p.handle {
                    p.pending = try p.libraryChange(
                      "Link to " + other.name, "group", ["id": use.id, "newID": other.id],
                      details:
                        "Keeps position, destination and effective fields as local exceptions. Other instances stay linked."
                    )
                  }
                }
              }
            }
          } else {
            Text("Object Defaults · " + (d.kind == "enemy" ? "Sentry" : RuleFields.name(d.kind)))
              .font(.headline)
            PlacementAction(p: p, object: d)
          }
          UseList(p: p)
          if let s = p.world?.sprites?.first(where: { $0.id == d.sprite }) {
            SpriteSummary(p: p, s: s, definition: use == nil ? d : nil)
          }
          Divider()
          BehaviorEditor(p: p, d: d, use: use).id("\(e.id)-\(p.revision)-\(p.nav.peers.sorted())")
        } else if e.kind == "flag", let bit = Int(e.key) {
          FlagInspector(p: p, bit: bit)
        } else if let image = p.index.pictures[e.id] {
          PictureInspector(p: p, image: image)
        } else if ["sprite", "sheet", "pose", "frame"].contains(e.kind) {
          if p.section == .art && e.kind != "sheet" {
            ItemInspector(project: p)
          }
          if e.kind == "sheet" || (e.kind == "sprite" && p.pose(p.tile) == nil) {
            SpriteInspector(p: p)
          }
        } else if e.kind == "room", let r = p.level, let w = p.world {
          Text(p.room == 0 ? "Starting room" : "Room").font(.headline)
          Text(p.roomSize(r).label).monospacedDigit()
          Text(
            r.scripted
              ? "Scripted actors" : "Save ID \(r.id ?? 0) · \(r.objects?.count ?? 0)/8 slots")
          Text(verbatim: "Entry point \(r.spawn ?? [])")
          if p.audio != nil {
            AudioFields(p: p, target: e.id, event: "enter", title: "On Enter")
            AudioFields(p: p, target: e.id, event: "leave", title: "On Leave")
          }
          ForEach(p.index.guides[p.room].portals) { portal in
            Button(portal.detail) {
              p.reveal("room:\(w.rooms[portal.destination].id ?? portal.destination)")
            }.buttonStyle(.link)
          }
          if let d = w.definitions?.first(where: { $0.kind == "player" }) {
            PlacementAction(p: p, object: d)
          }
          Menu("Build order · \(p.room+1)") {
            ForEach(w.rooms.indices, id: \.self) { i in
              Button(i == 0 ? "1 · Start" : "\(i+1)") {
                p.handle {
                  p.pending = try p.libraryChange(
                    "Reorder rooms", "order", ["id": r.id ?? 0, "index": i],
                    details:
                      "Room IDs and door destinations stay fixed. The first room starts a new game."
                  )
                }
              }
            }
          }
          ForEach(r.objects ?? [], id: \.id) { a in
            if let id = a.id {
              Button(p.index.entries["instance:" + id]?.name ?? a.kind) {
                p.reveal("instance:" + id)
              }.buttonStyle(.link)
            }
          }
        } else if e.kind == "file" || e.kind == "handler" {
          Text(e.source).font(.caption.monospaced())
          Button("Reveal in Code") { p.reveal("file:" + e.source) }
          if let link = p.index.handlers[e.id] {
            Text(link.symbol).font(.headline)
            let name = link.symbol.components(separatedBy: "::").last ?? ""
            DisclosureGroup("Source references") {
              ForEach(p.rust, id: \.self) { path in
                let lines = p.text(path).components(separatedBy: "\n")
                ForEach(
                  lines.indices.filter {
                    lines[$0].contains(name + "(") && !lines[$0].contains("fn " + name + "(")
                  }, id: \.self
                ) { i in
                  Button("\(path) · \(i+1)") {
                    p.reveal("file:" + path)
                    p.selectedLink = SourceLink(file: path, symbol: name, anchor: lines[i])
                  }
                }
              }
            }
            DisclosureGroup("Object uses") {
              ForEach(
                (p.world?.definitions ?? []).filter { d in
                  if link.symbol == "Room::drone" { return d.kind == "enemy" }
                  return link.file == "src/game.rs" || !["player", "enemy"].contains(d.kind)
                }
              ) { d in Button(d.name) { p.reveal("object:" + d.id) } }
            }
            Button("Shared Rust…") { p.propose() }
          }
          Text("Custom Rust behavior may differ from the starter.").font(.caption)
        } else if e.folder {
          Text("\(e.count) entries").foregroundStyle(.secondary)
        }
      } else {
        Text(p.name).font(.title2)
        Text("First room · \(p.world?.rooms.first?.name ?? "")")
        Text("8 actor slots per room · 128 dialogue pages")
        Toggle("Show connections", isOn: $p.nav.links)
        Toggle("Mark player starts", isOn: $p.nav.starts)
      }
      if !p.index.warnings.isEmpty {
        DisclosureGroup("Check library links") {
          Text(p.index.warnings.joined(separator: "\n")).font(.caption)
        }
      }
    }.frame(maxWidth: .infinity, alignment: .leading)
  }
}
struct LocationEditor: View {
  @ObservedObject var p: Project
  let use: Placement
  func coordinate(_ x: Bool) -> Binding<Int> {
    Binding(
      get: { x ? use.actor.x : use.actor.y },
      set: { v in
        p.performLibrary(
          "Move placement", "position",
          ["id": use.id, "x": x ? v : use.actor.x, "y": x ? use.actor.y : v])
      })
  }
  var body: some View {
    HStack {
      let bounds = p.level.map(p.roomSize) ?? RoomSize()
      Stepper("X \(use.actor.x)", value: coordinate(true), in: 0...(bounds.width - 1))
      Stepper("Y \(use.actor.y)", value: coordinate(false), in: 0...(bounds.height - 1))
    }
    if let target = use.actor.destination {
      Picker(
        "Change Destination",
        selection: Binding(
          get: { target },
          set: { v in
            p.performLibrary("Change Destination", "destination", ["id": use.id, "destination": v])
          })
      ) {
        ForEach(p.world?.rooms ?? [], id: \.id) { r in Text(r.name ?? "").tag(r.id ?? 0) }
      }
      Button("Go to " + use.actor.target) { p.reveal("room:\(target)") }
    }
  }
}
struct BehaviorEditor: View {
  @ObservedObject var p: Project
  let d: ObjectDefinition
  let use: Placement?
  @State private var event = 0
  var local: [String: Any] { use?.actor.overrides?.values ?? [:] }
  var fields: [String: Any] { d.defaults.values.merging(local) { _, b in b } }
  var targets: [Placement] {
    p.nav.peers.compactMap { p.index.entries[$0] }.filter { $0.kind == "instance" }.compactMap {
      p.index.placements[$0.key]
    }
  }
  var body: some View {
    if d.kind == "player" || d.kind == "enemy" {
      Picker("Event", selection: $event) {
        if d.kind == "player" { Text("Create").tag(0) } else { Text("Update").tag(0) }
        if d.kind == "player" { Text("Update").tag(1) }
        Text("Collision").tag(2)
      }.pickerStyle(.segmented).labelsHidden()
        .onAppear { if p.nav.focusField == "audio-hit" { event = 2 } }
      if event == 2 {
        Text("Walls block movement. A sentry hit resets the room and counts a hit.")
        if d.kind == "enemy", p.audio != nil {
          AudioFields(
            p: p, target: use.map { "instance:" + $0.id } ?? "object:" + d.id, event: "hit",
            title: "Hit Player")
        }
        Button("Open Collision Code") { p.code("Room::step") }
      } else if d.kind == "player" {
        if event == 0 {
          Text("A fresh game starts in the first room. Saved position takes priority.")
          Button("Open Entry Code") { p.code("Room::enter") }
        } else {
          Text(
            "Directional input moves one tile. Walk animation uses \(p.world?.ticks ?? 0) ticks per frame."
          )
          Button("Open Movement Code") { p.code("Room::step") }
        }
      } else {
        Text("Patrol · two clear cells to the right")
        if p.world?.patrol == true {
          field("interval", "Ticks per step")
        } else {
          Text("Fixed at 16 ticks in this game.")
        }
        Button("Open Patrol Code") { p.code("Room::drone") }
        if let use {
          if (p.level?.objects?.prefix(use.slot).filter { $0.kind == "enemy" }.count ?? 0) >= 2 {
            Text("Position unavailable in Pocket. Only the first two sentries publish coordinates.")
          }
          Button("Ask about this sentry…") { p.askMove() }
        }
      }
    } else {
      Text("Interact").font(.headline)
      Text("Stand on the tile and press A.").font(.caption)
      if targets.count > 1 {
        Text("\(targets.count) placements · only the edited field changes.").font(.callout)
      }
      if !p.hasRules || !p.standardBehavior {
        Text(
          "Custom or unavailable Rust · exact behavior unknown. Fields below are authored inputs."
        ).foregroundStyle(.orange)
      }
      field("need", "Must be on")
      if d.kind == "door" || d.kind == "beacon" { field("give", "Must be off") }
      Text("Success").font(.headline)
      if d.kind == "door" {
        Text("Enter " + (use?.actor.target ?? "the local destination"))
      } else if d.kind == "beacon" {
        Text("Finish game")
      } else {
        field("give", RuleFields.effect(d.kind))
      }
      field("text", "Message")
      if p.audio != nil {
        AudioFields(
          p: p, target: use.map { "instance:" + $0.id } ?? "object:" + d.id, event: "success",
          title: "Audio")
      } else if p.standardBehavior {
        Text("Sound · Confirm").font(.caption)
      }
      Text("Locked").font(.headline)
      field("locked", "Message")
      if p.audio != nil {
        AudioFields(
          p: p, target: use.map { "instance:" + $0.id } ?? "object:" + d.id, event: "locked",
          title: "Audio")
      } else if p.standardBehavior {
        Text("Sound · Denied").font(.caption)
      }
      if let use, !local.isEmpty {
        HStack {
          Button("Reset Event") { preview(use, "reset", local) }
          Button("Apply to Object…") { preview(use, "promote", local) }
        }
      }
      if p.hasRules {
        HStack {
          Button("Requirement") { p.code("rules::requirement") }
          Button("Open Code") { p.code("rules::interaction") }
        }
        if use != nil, let s = p.ruleSelection {
          Button("Ask Codex · This Instance…") { p.askInteraction(s) }
        }
      } else {
        Button("Open Code") { p.reveal("file:" + interactionFile) }
      }
    }
  }
  func preview(_ u: Placement, _ action: String, _ values: [String: Any]) {
    p.handle { p.pending = try p.fieldChange(d, u, action, values) }
  }
  @ViewBuilder func field(_ key: String, _ label: String) -> some View {
    let effective = fields[key]
    let over = local[key] != nil
    let values = targets.compactMap { u -> String? in
      guard let other = p.world?.definitions?.first(where: { $0.id == u.actor.definition }),
        let v = u.actor.overrides?.values[key] ?? other.defaults.values[key]
      else { return nil }
      return String(describing: v)
    }
    let mixed = Set(values).count > 1
    if use == nil || values.count == targets.count {
      VStack(alignment: .leading, spacing: 5) {
        Text(
          label + " · "
            + (mixed ? "Mixed" : use == nil ? "Object" : over ? "Override" : "Inherited")
        ).font(.callout.bold())
        if let mask = effective as? Int, key != "interval" {
          Menu(mixed ? "Choose lamps" : "Lamps · " + RuleFields.lamps(UInt8(clamping: mask))) {
            ForEach(0..<8, id: \.self) { i in
              Button(((mask & (1 << i)) != 0 ? "✓ " : "") + p.index.org.label(i) + " · Lamp \(i+1)")
              { write(key, mask ^ (1 << i)) }
            }
            Button("None") { write(key, 0) }
          }
          ForEach((0..<8).filter { mask & (1 << $0) != 0 }, id: \.self) { i in
            Button("Reveal in Variables · " + p.index.org.label(i)) { p.reveal("flag:\(i)") }
              .buttonStyle(.link)
          }
        } else if let n = effective as? Int {
          Picker("Ticks", selection: Binding(get: { n }, set: { write(key, $0) })) {
            ForEach([8, 16, 32], id: \.self) { Text(String($0)).tag($0) }
          }.pickerStyle(.segmented).labelsHidden()
        } else if let text = effective as? String {
          MessageField(
            text: text, mixed: mixed, focus: p.nav.focusField == key, art: p.world?.art ?? []
          ) { write(key, $0) }
        }
        if let use, over {
          HStack {
            Button("Reset Field") { preview(use, "reset", [key: local[key]!]) }
            Button("Apply to Object…") { preview(use, "promote", [key: local[key]!]) }
          }.controlSize(.small)
        } else if use == nil {
          Button("Ask · Object Defaults…") { p.askDefaults(d, key) }.buttonStyle(.link).font(
            .caption)
        }
      }
    }
  }
  func write(_ key: String, _ v: Any) {
    p.handle {
      let recipients = use != nil && targets.count > 1 ? targets.map(\.id) : nil
      let edit = try p.fieldChange(
        d, use, use == nil ? "defaults" : "override", [key: v], recipients: recipients)
      if use == nil && !(p.index.uses[d.id] ?? []).isEmpty || targets.count > 1 {
        p.pending = edit
      } else {
        try p.apply(edit)
      }
    }
  }
}
struct MessageField: View {
  let text: String, mixed: Bool, focus: Bool
  let art: [String]
  let commit: (String) -> Void
  @State private var draft = ""
  @FocusState private var focused: Bool
  var body: some View {
    TextField(mixed ? "Mixed" : "A–Z · | starts a page", text: $draft).focused($focused)
      .onSubmit { commit(draft) }.onAppear {
        draft = mixed ? "" : text
        focused = focus
      }
    if !draft.isEmpty { DialoguePages(text: draft, art: art) }
    Button("Set Message") { commit(draft) }.controlSize(.small)
  }
}
struct DialoguePages: View {
  let text: String
  let art: [String]
  var body: some View {
    let pages = text.components(separatedBy: "|")
    ForEach(pages.indices, id: \.self) { i in
      let s = pages[i]
      VStack(alignment: .leading) {
        let font = Array(" ABCDEFGHIJKLMNOPQRSTUVWXYZ.!?-:")
        if s.isEmpty || s.count > 32 || s.contains(where: { !font.contains($0) }) {
          Text("Use 1–32 characters per page. A–Z, space and .!?-: are supported.").foregroundStyle(
            .orange)
        } else {
          Canvas { ctx, size in
            let pixel = size.width / 128
            for (n, c) in s.padding(toLength: 32, withPad: " ", startingAt: 0).enumerated() {
              let tile = 40 + (font.firstIndex(of: c) ?? 0)
              guard art.indices.contains(tile) else { continue }
              for (i, shade) in art[tile].enumerated() {
                let x = CGFloat((n % 16) * 8 + i % 8) * pixel
                let y = CGFloat((n / 16) * 8 + i / 8) * pixel
                ctx.fill(
                  Path(CGRect(x: x, y: y, width: pixel + 0.1, height: pixel + 0.1)),
                  with: .color(SpriteImage.palette[shade.wholeNumberValue ?? 0]))
              }
            }
          }.aspectRatio(8, contentMode: .fit).frame(maxWidth: 320).accessibilityLabel(s)
        }
        Text("Page \(i+1) · \(s.count)/32").font(.caption)
      }.padding(5).background(.quaternary, in: RoundedRectangle(cornerRadius: 4))
    }
  }
}
struct FlagInspector: View {
  @ObservedObject var p: Project
  let bit: Int
  var body: some View {
    let org = p.index.org
    let label = org.flagField == .flags ? "Flag" : "Lamp \(bit+1)"
    Text("\(label) · \(org.flagPath) bit \(bit)").font(.callout.monospaced())
    Button("Rename…") {
      if let name = p.nameDialog(label, org.label(bit)), let e = p.selection {
        p.modifyEntry(e, name: name)
      }
    }
    if let value = org.observedFlags(p.captured?.capture.state) {
      Text("Captured · " + (value & (1 << bit) == 0 ? "Off" : "On"))
    }
    if !p.standardBehavior { Text("Custom Rust · possible uses from authored masks only.") }
    ForEach(["Reads", "Writes"], id: \.self) { role in
      Text(role).font(.headline)
      ForEach(p.index.placements.values.sorted { $0.label < $1.label }) { u in
        let a = u.actor
        let gate = ["door", "beacon"].contains(a.kind)
        let mask = UInt8(1 << bit)
        let need = (a.need ?? 0) & mask != 0
        let give = (a.give ?? 0) & mask != 0
        if a.kind != "enemy" && (role == "Reads" ? (need || (gate && give)) : (!gate && give)) {
          Button(
            (role == "Reads" ? (need ? "On" : "Off") : (a.kind == "switch" ? "Toggle" : "Grant"))
              + " · " + u.label
          ) { p.reveal("instance:" + u.id) }.buttonStyle(.link)
        }
      }
    }
  }
}

struct DialogueReview: View {
  @ObservedObject var p: Project
  @State private var query = ""
  struct Line: Identifiable {
    var id: String { key + field }
    let key, field, name, message: String
    let uses: [Placement]
    var pages: Int { message.components(separatedBy: "|").count }
  }
  var lines: [Line] {
    var result = [Line]()
    for d in p.world?.definitions ?? [] {
      let uses = p.index.uses[d.id] ?? []
      for field in ["text", "locked"] {
        let inheriting = uses.filter { $0.actor.overrides?.values[field] == nil }
        if let message = d.defaults.values[field] as? String, !message.isEmpty {
          result.append(
            Line(
              key: "object:" + d.id, field: field, name: d.name, message: message, uses: inheriting)
          )
        }
        for u in uses {
          if let message = u.actor.overrides?.values[field] as? String, !message.isEmpty {
            result.append(
              Line(
                key: "instance:" + u.id, field: field, name: u.label, message: message, uses: [u]))
          }
        }
      }
    }
    return result
  }
  var body: some View {
    let all = lines
    VStack {
      TextField("Search dialogue or rooms", text: $query)
      Text(
        "\(all.reduce(0){$0+$1.pages}) authored · \(all.reduce(0){$0+$1.pages*$1.uses.count})/128 expanded pages"
      )
      List(
        all.filter { l in
          query.isEmpty
            || ([l.name, l.message] + l.uses.map(\.label)).joined(separator: " ")
              .localizedCaseInsensitiveContains(query)
        }
      ) { line in
        VStack(alignment: .leading) {
          Button(line.name + " · " + (line.field == "text" ? "Success" : "Locked")) {
            p.reveal(line.key)
            p.nav.focusField = line.field
          }
          DialoguePages(text: line.message, art: p.world?.art ?? [])
          Text("\(line.pages) pages × \(line.uses.count) uses")
          ForEach(line.uses) { u in
            Button(u.label) {
              p.reveal("instance:" + u.id)
              p.nav.focusField = line.field
            }.buttonStyle(.link)
          }
        }
      }
    }.padding()
  }
}

private struct PlacementAction: View {
  @ObservedObject var p: Project
  let object: ObjectDefinition
  var body: some View {
    let player = object.kind == "player"
    if p.level?.scripted == true {
      Label(Project.scriptedPlacement, systemImage: "chevron.left.forwardslash.chevron.right")
        .font(.callout)
      Button("Open Entry Code") {
        let enter = "handler:src/game.rs:Room::enter"
        p.reveal(p.index.handlers[enter] != nil ? enter : "file:src/game.rs")
      }.buttonStyle(.link)
    } else if p.settings.actorsLocked {
      Label("Actors are locked", systemImage: "lock").font(.caption)
      Button(player ? "Unlock and Move Player Start" : "Unlock and Place in Room") {
        p.startPlacement(object.id, unlock: true)
      }
    } else {
      Button(player ? "Move Player Start" : "Place in Room", systemImage: "plus.viewfinder") {
        p.startPlacement(object.id)
      }.buttonStyle(.borderedProminent)
    }
  }
}
