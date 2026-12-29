// SPDX-License-Identifier: MIT
import SwiftUI
import UniformTypeIdentifiers

struct SheetInput: Identifiable {
  struct Grid: Decodable {
    let columns, rows: Int
    let cells: [String]
  }
  let id = UUID()
  let grid: Grid
  let name, parent: String
  var original: SpriteSheet?
  var reimport = false
  var drawing: SingleSprite?
  @MainActor static func pick(
    parent: String = "", sheet: SpriteSheet? = nil, reimport: Bool = false
  ) throws -> SheetInput? {
    let panel = NSOpenPanel()
    panel.allowedContentTypes = [.png]
    panel.allowsMultipleSelection = false
    guard panel.runModal() == .OK, let url = panel.url else { return nil }
    let bytes = try SourceFile.read(
      url.lastPathComponent, in: url.deletingLastPathComponent(), limit: 131072
    ).bytes
    let grid = try JSONDecoder().decode(Grid.self, from: Author.run(bytes, "sheet", [:]).0)
    if let sheet, !reimport {
      try ensureStudio(
        sheet.columns == grid.columns && sheet.rows == grid.rows,
        "Grid changed. Import the new sheet separately and remap the cells before replacing the original."
      )
    }
    return SheetInput(
      grid: grid, name: url.lastPathComponent, parent: parent, original: sheet, reimport: reimport)
  }
}
extension World {
  var freePairs: [Int] {
    var used = Set((sprites ?? []).flatMap { Array($0.tiles) })
    for r in rooms { used.formUnion(r.rows.joined().compactMap { Int(String($0), radix: 32) }) }
    return (Array(8...16) + Array(25...30)).filter { !used.contains($0) && !used.contains($0 + 1) }
  }
}
extension Project {
  func recordingCells(_ edit: ChangeSet, sprite s: NamedSprite, drawing: SingleSprite) throws
    -> ChangeSet
  {
    try ensureStudio(picture?.id == drawing.id && edit.revision == revision && edit.before == files)
    let copy = SingleSprite.Copy(
      spriteID: s.id, sheetID: s.sheet, tiles: Array(s.tiles), cells: s.cells)
    var edits = edit.after.filter { edit.before[$0.key] != $0.value }
    edits[spriteSource] = try recordingCopy(copy, from: drawing)
    var combined = try change(edit.title, edits, details: edit.description)
    combined.scope = edit.scope
    return combined
  }
  func spriteFrame(_ s: NamedSprite, _ art: [String]) -> [String: Any] {
    [
      "sprite": [
        "id": s.id, "name": s.name, "role": s.role, "cells": s.cells, "sheet": s.sheet,
        "tile": s.tile,
      ] as [String: Any], "art": art,
    ]
  }
  func uniqueSprite(_ s: NamedSprite, _ d: ObjectDefinition) {
    guard let w = world, let tile = freeGamePairs.first, s.role == "tiles",
      let name = nameDialog("Make Sprite Unique", s.name + " copy")
    else { return }
    let copy = NamedSprite(
      id: UUID().uuidString, name: name, sheet: s.sheet, role: s.role, tile: tile, cells: s.cells)
    handle {
      pending = try libraryChange(
        "Make Sprite Unique", "import",
        ["sprites": [spriteFrame(copy, s.tiles.map { w.art[$0] })], "assign": d.id],
        details:
          "Copy to tiles \(tile)–\(tile+1) for all uses of \(d.name). Other objects keep the original art."
      )
    }
  }
}

struct SheetEditor: View {
  @ObservedObject var p: Project
  let input: SheetInput
  @Environment(\.dismiss) private var dismiss
  @State private var selected = [Int]()
  @State private var cursor = 0
  @State private var frame = 0
  @State private var name = ""
  @State private var role = "tiles"
  @State private var message = ""
  @State private var preview = false
  @State private var sheetID = UUID().uuidString
  @State private var remap = [Int: Int]()
  @State private var remapping: Int?
  var changedGrid: Bool {
    guard let s = input.original, input.reimport else { return false }
    return s.columns != grid.columns || s.rows != grid.rows
  }
  var coordinates: [Int] { Array(Set(originalSprites.flatMap(\.cells))).sorted() }
  func mapped(_ n: Int) -> Int? { changedGrid ? remap[n] : n }
  var needsMapping: Bool { changedGrid && coordinates.contains { remap[$0] == nil } }
  var grid: SheetInput.Grid { input.grid }
  var originalSprites: [NamedSprite] {
    (p.world?.sprites ?? []).filter { $0.sheet == input.original?.id }
  }
  var replace: NamedSprite? { role == "tiles" ? nil : p.world?.sprites?.first { $0.role == role } }
  var destination: Int? {
    replace?.tile ?? (role == "tiles" ? p.freeGamePairs.first : role == "player" ? 32 : 36)
  }
  var requirement: String? {
    if input.reimport {
      if originalSprites.isEmpty { return "There are no frames to replace on this sheet." }
      return needsMapping ? "Remap every saved cell before replacing frames." : nil
    }
    if role != "tiles" && !p.poses.isEmpty {
      return "Reserved poses must be edited as whole images."
    }
    if name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return "Name the sprite." }
    guard destination != nil else { return "No compatible tile range is available." }
    switch role {
    case "tiles":
      return (1...2).contains(selected.count) ? nil : "Select one static cell or two states."
    case "player": return (1...4).contains(selected.count) ? nil : "Select one to four walk frames."
    default: return selected.count == 2 ? nil : "Select two sentry frames."
    }
  }
  var orderedCells: [Int] {
    role == "tiles" && selected.count == 1 ? selected + selected : selected
  }
  func selectCell(_ i: Int) {
    cursor = i
    if changedGrid {
      if let old = remapping ?? coordinates.first(where: { remap[$0] == nil }) {
        remap[old] = i
        remapping = coordinates.first(where: { remap[$0] == nil })
      }
      return
    }
    guard !input.reimport else { return }
    if let n = selected.firstIndex(of: i) {
      selected.remove(at: n)
    } else if selected.count < 4 {
      selected.append(i)
    }
    frame = 0
  }
  func cellState(_ i: Int) -> String {
    if let n = selected.firstIndex(of: i) { return "Selected, frame \(n + 1)" }
    return "Unselected"
  }
  func submit() {
    do {
      guard let w = p.world else { return }
      let source = input.original?.id ?? sheetID
      var args = [String: Any]()
      if input.original == nil {
        args["sheet"] =
          ["id": source, "name": input.name, "columns": grid.columns, "rows": grid.rows]
          as [String: Any]
      }
      let sprites: [NamedSprite]
      if input.reimport {
        try ensureStudio(!needsMapping, "Remap every saved cell before reimporting.")
        if changedGrid {
          args["resize"] =
            ["id": source, "columns": grid.columns, "rows": grid.rows] as [String: Any]
        }
        args["reimport"] = true
        sprites = originalSprites.map { s in
          NamedSprite(
            id: s.id, name: s.name, sheet: s.sheet, role: s.role, tile: s.tile,
            cells: s.cells.compactMap(mapped))
        }
      } else {
        guard let tile = destination else {
          throw StudioError("No compatible tile pair is available.")
        }
        if let requirement { throw StudioError(requirement) }
        let s = NamedSprite(
          id: replace?.id ?? UUID().uuidString, name: name, sheet: source, role: role, tile: tile,
          cells: orderedCells)
        sprites = [s]
      }
      var details = [String]()
      args["sprites"] = sprites.map { s in
        let art = s.cells.map { grid.cells[$0] }
        let changed = s.tiles.enumerated().filter { w.art[$0.element] != art[$0.offset] }.map {
          String($0.element)
        }
        details.append(
          s.name + " · changed tiles " + changed.joined(separator: ", ") + "\n" + p.usage(s))
        return p.spriteFrame(s, art)
      }
      var edit = try p.libraryChange(
        input.reimport ? "Reimport Sheet" : "Import Sprite", "import", args,
        details: "Overwrites any local pixel edits on these frames.\n"
          + details.joined(separator: "\n"),
        file: input.original == nil ? ("sheet:" + source, input.parent) : nil)
      if let drawing = input.drawing, let s = sprites.first {
        edit = try p.recordingCells(edit, sprite: s, drawing: drawing)
      }
      try p.apply(edit)
      p.reveal(input.reimport ? "sheet:" + source : "sprite:" + (sprites.first?.id ?? ""))
      dismiss()
    } catch { message = error.localizedDescription }
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text(input.name + " · \(grid.columns*8) × \(grid.rows*8)").font(.title2.bold())
      if input.reimport {
        Text("Match saved coordinates. Local edits on the listed frames will be replaced.")
          .foregroundStyle(.orange)
        if changedGrid {
          Text("Grid changed. Choose an old cell, then its replacement below.")
          ScrollView(.horizontal) {
            HStack {
              ForEach(coordinates, id: \.self) { n in
                Button("\(n+1) → " + (remap[n].map { String($0 + 1) } ?? "?")) { remapping = n }
                  .tint(remapping == n ? .accentColor : .secondary)
              }
            }
          }
        }
        ForEach(originalSprites) { s in
          let changed = s.cells.indices.filter {
            guard let n = mapped(s.cells[$0]) else { return true }
            return grid.cells[n] != p.world?.art[s.tile + $0]
          }
          Text(
            s.name + " · changed tiles "
              + changed.map { String(s.tile + $0) }.joined(separator: ", ") + "\n" + p.usage(s))
        }
      } else {
        TextField("Sprite name", text: $name)
        Picker("Frames", selection: $role) {
          Text("Static or Unlit / Lit").tag("tiles")
          Text("Walk · 1–4").tag("player").disabled(!p.poses.isEmpty)
          Text("Sentry · 2").tag("enemy").disabled(!p.poses.isEmpty)
        }.pickerStyle(.segmented)
        if let tile = destination {
          Text("Start tile \(tile) · \(p.freeGamePairs.count) possible pair positions")
        } else {
          Text("No compatible pair remains.").foregroundStyle(.orange)
        }
        if let replace {
          Text("Replace shared " + replace.name + " · " + p.usage(replace)).foregroundStyle(.orange)
        }
      }
      ScrollViewReader { proxy in
        ScrollView([.vertical, .horizontal]) {
          LazyVGrid(columns: Array(repeating: GridItem(.fixed(54)), count: grid.columns)) {
            ForEach(grid.cells.indices, id: \.self) { i in
              Button {
                selectCell(i)
              } label: {
                VStack {
                  SpriteImage(
                    colors: grid.cells[i].compactMap(\.wholeNumberValue),
                    transparent: role != "tiles", ink: p.ink(destination ?? 0)
                  ).frame(width: 44, height: 44)
                  Text("\(i+1)").font(.caption.monospacedDigit())
                }.padding(3).background(
                  selected.contains(i) ? Color.accentColor.opacity(0.4) : .clear)
              }.buttonStyle(.plain).focusable(false).id(i)
                .overlay {
                  if i == cursor {
                    RoundedRectangle(cornerRadius: 4).stroke(Color.accentColor, lineWidth: 2)
                  }
                }
                .accessibilityLabel("Cell \(i+1)").accessibilityValue(cellState(i)).disabled(
                  input.reimport && !changedGrid)
            }
          }
        }.frame(maxWidth: .infinity)
          .modifier(
            GridCursor(
              index: $cursor, columns: grid.columns, rows: grid.rows,
              label: "Sheet cell \(cursor + 1)", detail: cellState(cursor)
            ) { selectCell(cursor) }
          )
          .onChange(of: cursor) { _, value in proxy.scrollTo(value) }
      }
      if !input.reimport && !selected.isEmpty {
        HStack {
          ForEach(selected.indices, id: \.self) { n in
            Button("Cell \(selected[n]+1)") { frame = n }.tint(
              n == frame ? .accentColor : .secondary)
          }
          Button("Earlier") {
            selected.swapAt(frame, frame - 1)
            frame -= 1
          }.disabled(frame == 0)
          Button("Later") {
            selected.swapAt(frame, frame + 1)
            frame += 1
          }.disabled(frame + 1 >= selected.count)
          Toggle("Play", isOn: $preview)
          TimelineView(.animation(minimumInterval: 1 / 30)) { time in
            let tick = role == "enemy" ? 8 : p.world?.ticks ?? 8
            let n =
              preview
              ? (Int(time.date.timeIntervalSinceReferenceDate * 60) / tick) % max(1, selected.count)
              : frame
            if selected.indices.contains(n) {
              SpriteImage(
                colors: grid.cells[selected[n]].compactMap(\.wholeNumberValue),
                transparent: role != "tiles", ink: p.ink(destination ?? 0)
              ).frame(width: 56, height: 56)
            }
          }
        }
      }
      if let requirement {
        Text(requirement).font(.callout)
      } else if role == "tiles" && !input.reimport && selected.count == 1 {
        Text("Static sprite · the same cell fills both Unlit and Lit tiles.").font(.callout)
      }
      if !message.isEmpty { Text(message).foregroundStyle(.orange) }
      HStack {
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Spacer()
        Button(input.reimport ? "Replace Listed Frames" : "Import to Draft") { submit() }.disabled(
          requirement != nil
        )
        .buttonStyle(.borderedProminent)
      }
    }.padding(20).frame(width: 660, height: 590).onAppear {
      name = (input.name as NSString).deletingPathExtension
      if input.drawing != nil && grid.cells.count == 1 { selected = [0] }
    }
  }
}
struct SpriteSummary: View {
  @ObservedObject var p: Project
  let s: NamedSprite
  let definition: ObjectDefinition?
  var body: some View {
    if let w = p.world {
      GroupBox("Sprite · " + s.name) {
        VStack(alignment: .leading, spacing: 5) {
          if let n = p.index.entries["sprite:" + s.id]?.artIndex, let pose = p.pose(n),
            let image = p.tileImage(n, transparent: s.role != "tiles")
          {
            Button {
              p.reveal("sprite:" + s.id)
            } label: {
              image.frame(width: 96, height: 96)
            }.buttonStyle(.plain).accessibilityLabel("Edit " + pose.name)
            Text("16 × 16 · 4 tiles")
            DisclosureGroup("Tile details") {
              Text(pose.tiles.map(String.init).joined(separator: ", ")).font(.caption)
            }
          } else {
            HStack {
              ForEach(Array(s.tiles.prefix(s.isStatic ? 1 : s.cells.count)), id: \.self) { t in
                Button {
                  p.selectArt(t)
                } label: {
                  VStack {
                    SpriteImage(
                      colors: w.art[t].compactMap(\.wholeNumberValue),
                      transparent: s.role != "tiles",
                      ink: p.ink(t)
                    ).frame(width: 42, height: 42)
                    Text(
                      s.isStatic
                        ? "Static" : s.role == "tiles" ? (t == s.tile ? "Unlit" : "Lit") : "\(t)"
                    ).font(.caption)
                  }
                }.buttonStyle(.plain)
              }
            }
            Text(
              "8 × 8 · " + (s.isStatic ? "Static · " : "\(s.cells.count) frames · ")
                + (w.sheets?.first { $0.id == s.sheet }?.name ?? ""))
          }
          Text(p.usage(s)).font(.caption)
          if definition == nil && s.role == "tiles" {
            Menu("Assign to Object…") {
              ForEach((w.definitions ?? []).filter { !["player", "enemy"].contains($0.kind) }) {
                d in
                Button(d.name) {
                  p.handle {
                    p.pending = try p.libraryChange(
                      "Assign " + s.name, "sprite",
                      ["id": d.id, "sprite": s.id],
                      details: "Update all placements of " + d.name
                        + ". The previous sprite stays in Sprites.")
                  }
                }.disabled(d.sprite == s.id)
              }
            }
          }
          Button("Edit Sprite") { p.reveal("sprite:" + s.id) }.buttonStyle(.link)
          if let definition {
            Menu("Assign Sprite…") {
              ForEach((w.sprites ?? []).filter { $0.role == s.role }) { other in
                Button(p.index.paths["sprite:" + other.id] ?? other.name) {
                  p.handle {
                    p.pending = try p.libraryChange(
                      "Assign " + other.name, "sprite", ["id": definition.id, "sprite": other.id],
                      details: "All placements of " + definition.name + "\n" + p.usage(other))
                  }
                }.disabled(other.id == s.id)
              }
            }
            if s.role == "tiles" && !p.freeGamePairs.isEmpty {
              Button("Make Sprite Unique…") { p.uniqueSprite(s, definition) }
            }
          }
        }.frame(maxWidth: .infinity, alignment: .leading)
      }
    }
  }
}
struct SpriteWorkspace: View {
  @ObservedObject var p: Project
  var body: some View {
    if let e = p.selection, e.kind == "sheet", let w = p.world,
      let sheet = w.sheets?.first(where: { $0.id == e.key })
    {
      SavedSheet(p: p, sheet: sheet, w: w).id(sheet.id)
    } else {
      ArtCanvas(project: p).id(p.nav.selected)
    }
  }
}
private struct SavedSheet: View {
  @ObservedObject var p: Project
  let sheet: SpriteSheet
  let w: World
  @State private var cursor = 0
  func frame(_ n: Int) -> (NamedSprite, Int)? {
    guard let s = w.sprites?.first(where: { $0.sheet == sheet.id && $0.cells.contains(n) }),
      let frame = s.cells.firstIndex(of: n)
    else { return nil }
    return (s, frame)
  }
  func label(_ n: Int) -> String {
    guard let (sprite, frame) = frame(n) else { return "Cell \(n+1), empty" }
    return "\(sprite.name), frame \(frame+1), cell \(n+1)"
  }
  func activate(_ n: Int) {
    guard let (sprite, frame) = frame(n) else {
      p.status = "Empty cell. Choose Add Cells from PNG."
      return
    }
    p.selectArt(sprite.tile + frame)
  }
  var body: some View {
    ScrollViewReader { proxy in
      ScrollView([.vertical, .horizontal]) {
        LazyVGrid(columns: Array(repeating: GridItem(.fixed(70)), count: sheet.columns)) {
          ForEach(0..<(sheet.rows * sheet.columns), id: \.self) { n in
            VStack {
              if let (sprite, i) = frame(n) {
                Button {
                  activate(n)
                } label: {
                  SpriteImage(
                    colors: w.art[sprite.tile + i].compactMap(\.wholeNumberValue),
                    transparent: sprite.role != "tiles", ink: p.ink(sprite.tile + i)
                  ).frame(width: 62, height: 62)
                }.buttonStyle(.plain).focusable(false).accessibilityLabel(label(n))
              } else {
                Rectangle().stroke(.secondary).frame(width: 62, height: 62)
              }
              Text("Cell \(n+1)").font(.caption)
            }.id(n).overlay {
              if n == cursor {
                RoundedRectangle(cornerRadius: 4).stroke(Color.accentColor, lineWidth: 2)
              }
            }
          }
        }.padding()
      }
      .modifier(
        GridCursor(
          index: $cursor, columns: sheet.columns, rows: sheet.rows,
          label: sheet.name, detail: label(cursor)
        ) { activate(cursor) }
      )
      .onChange(of: cursor) { _, n in proxy.scrollTo(n) }
    }
  }
}
struct SpriteInspector: View {
  @ObservedObject var p: Project
  @State private var importer: SheetInput?
  var body: some View {
    if let w = p.world, let e = p.selection {
      let sprite = w.sprites?.first { $0.id == e.key }
      let key = sprite?.sheet ?? e.key
      VStack(alignment: .leading, spacing: 8) {
        if let source = w.sheets?.first(where: { $0.id == key }) {
          Button("Reveal Sheet · " + source.name) { p.reveal("sheet:" + key) }
          Button("Add Cells from PNG…") {
            p.handle { importer = try SheetInput.pick(sheet: source) }
          }
          Button("Reimport…") {
            p.handle { importer = try SheetInput.pick(sheet: source, reimport: true) }
          }
        }
        if let s = sprite {
          SpriteSummary(p: p, s: s, definition: nil)
          if s.role == "player" { AnimationPanel(p: p, world: w) }
          if s.role == "enemy" {
            TimelineView(.animation(minimumInterval: 1 / 30)) { time in
              let tile = 36 + (Int(time.date.timeIntervalSinceReferenceDate * 60) / 8) % 2
              SpriteImage(
                colors: w.art[tile].compactMap(\.wholeNumberValue), transparent: true,
                ink: p.ink(tile)
              )
              .frame(width: 72, height: 72)
            }
          }
          Button("Ask · Shared Art…") { p.askArt() }
          ForEach(w.rooms, id: \.id) { room in
            if let id = room.id, let count = p.index.terrainUses[s.id]?[id] {
              Button("\(room.name ?? "Room") · \(count) painted cells") { p.reveal("room:\(id)") }
            }
          }
          ForEach((w.definitions ?? []).filter { $0.sprite == s.id }) { d in
            Button(d.name) { p.reveal("object:" + d.id) }
            ForEach(p.index.uses[d.id] ?? []) { u in
              Button(u.label) { p.reveal("instance:" + u.id) }.buttonStyle(.link)
            }
          }
        } else {
          ForEach((w.sprites ?? []).filter { $0.sheet == key }) { s in
            Button(s.name) { p.reveal("sprite:" + s.id) }
          }
        }
      }.sheet(item: $importer) { SheetEditor(p: p, input: $0) }
    }
  }
}
