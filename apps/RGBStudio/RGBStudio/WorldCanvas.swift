// SPDX-License-Identifier: MIT
import SwiftUI

extension Project {
  static let scriptedPlacement =
    "This wide room uses code for player starts and actors. Edit its entry logic in Code."
  var placementBlock: String? {
    if level?.scripted == true { return Self.scriptedPlacement }
    return settings.actorsLocked ? "Unlock actors to place here." : nil
  }
  func setRoomTool(_ tool: LibraryNavigation.Tool) {
    if tool == .place, let reason = placementBlock {
      status = reason
      return
    }
    nav.tool = tool
    if tool != .place {
      nav.copyID = nil
      nav.placement = nil
    }
  }
  func startPlacement(_ id: String, unlock: Bool = false) {
    if unlock && settings.actorsLocked && level?.scripted == false {
      updateSettings { $0.actorsLocked = false }
    }
    if let reason = placementBlock {
      setRoomTool(.select)
      status = reason
      return
    }
    nav.placement = id
    nav.copyID = nil
    nav.tool = .place
    nav.mode = .room
    section = .room
  }
  // A lightweight preview over the compiled draft. Every commit is revalidated
  // by rgb_rom::studio::validate_editor, including drag, keyboard, inspector and proposals.
  func cellDescription(_ pos: Int) -> String {
    guard let level, roomSize(level).contains(pos) else { return "Outside room" }
    let x = pos % level.columns
    let y = pos / level.columns
    if level.spawn == [x, y] { return "Player start" }
    if let a = level.objects?.first(where: { a in
      a.y == y && (a.x == x || (a.kind == "enemy" && x > a.x && x <= a.x + 2))
    }) {
      let name = index.entries["object:" + (a.definition ?? "")]?.name ?? a.kind
      return a.x == x ? name : name + " patrol"
    }
    return "17".contains(Array(level.rows[y])[x]) ? "Wall" : "Floor"
  }
  func placementIssue(_ pos: Int, _ d: ObjectDefinition) -> String? {
    if let reason = placementBlock { return reason }
    if d.kind != "player" && (level?.objects?.count ?? 0) >= 8 {
      return "All eight slots are occupied."
    }
    for dx in 0...(d.kind == "enemy" ? 2 : 0) {
      let cell = cellDescription(pos + dx)
      if cell != "Floor" || pos % (level?.columns ?? 20) + dx >= (level.map(roomSize)?.width ?? 20)
      {
        return dx == 0 ? "Blocked by \(cell)." : "Patrol needs two clear cells to the right."
      }
    }
    return nil
  }
  func activateCell(_ pos: Int, drop: String? = nil) {
    guard let level, let roomID = level.id, roomSize(level).contains(pos) else { return }
    cell = pos
    let x = pos % level.columns
    let y = pos / level.columns
    let occupant = level.objects?.first { $0.x == x && $0.y == y }
    let target = drop ?? nav.placement
    handle {
      switch drop == nil ? nav.tool : .place {
      case .select:
        if let id = occupant?.id {
          choose("instance:" + id)
        } else if level.spawn == [x, y],
          let d = world?.definitions?.first(where: { $0.kind == "player" })
        {
          choose("object:" + d.id)
        } else {
          choose("room:\(roomID)")
        }
      case .paint: stroke([[pos, nav.brush]])
      case .erase:
        if let id = occupant?.id {
          pending = try libraryChange(
            "Erase placement", "remove", ["id": id],
            details:
              "Actor layer · \(occupant?.kind ?? "") at (\(x), \(y)) in \(level.name ?? ""). Terrain stays in place."
          )
        } else {
          stroke([[pos, 0]], erasing: true)
        }
      case .place:
        if let reason = placementBlock { throw StudioError(reason) }
        guard let target, let d = world?.definitions?.first(where: { $0.id == target }) else {
          throw StudioError("Choose an object to place.")
        }
        if d.kind == "player" {
          pending = try libraryChange(
            "Move Player start", "start", ["roomID": roomID, "x": x, "y": y],
            details:
              "\(level.name ?? "") · \(level.spawn ?? []) → [\(x), \(y)]. Existing saves keep their position."
          )
          return
        }
        let id = UUID().uuidString
        let copy = drop == nil ? nav.copyID.flatMap { index.placements[$0]?.actor } : nil
        var item: [String: Any] = [
          "id": id, "definition": target, "x": x, "y": y,
          "overrides": copy?.overrides?.values ?? [:],
        ]
        if d.kind == "door" {
          item["destination"] =
            copy?.destination ?? world?.rooms.first { $0.id != roomID }?.id ?? roomID
        }
        let edit = try libraryChange(
          "Place " + d.name, "place", ["roomID": roomID, "item": item], copying: copy?.id)
        try apply(edit)
        choose("instance:" + id)
      }
    }
  }
}

/// The spawn is a tile coordinate. A full pose extends above and around that tile.
struct RoomSprite {
  let image: SpriteImage

  @MainActor init?(_ project: Project, _ definition: ObjectDefinition?) {
    guard let definition,
      let art = project.index.entries["object:" + definition.id]?.artIndex,
      let sprite = project.tileImage(
        art, transparent: definition.kind == "player" || definition.kind == "enemy")
    else { return nil }
    image = sprite
  }

  func frame(_ x: Int, _ y: Int, _ unit: CGFloat) -> CGRect {
    let cell = CGRect(x: CGFloat(x) * unit, y: CGFloat(y) * unit, width: unit, height: unit)
    guard image.columns == 16 else { return cell }
    // The character's anchor at pixel (8, 11) sits at the center of the spawn tile.
    let pixel = unit / 8
    return CGRect(
      x: cell.midX - 8 * pixel, y: cell.midY - 11 * pixel, width: 16 * pixel, height: 16 * pixel)
  }

  func hit(_ point: CGPoint, spawn: [Int], unit: CGFloat) -> Bool {
    let rect = frame(spawn[0], spawn[1], unit)
    guard rect.contains(point) else { return false }
    let x = Int((point.x - rect.minX) * 8 / unit)
    let y = Int((point.y - rect.minY) * 8 / unit)
    let i = y * image.columns + x
    return image.colors.indices.contains(i) && image.colors[i] != 0
  }
}

struct RoomImage: View {
  let w: World, r: Level, bounds: RoomSize
  let player: RoomSprite?
  let guides: RoomGuides
  let colors: ColorPreview?
  var active: String? = nil, selected: String? = nil
  var collision = false, patrol = false, portals = true, starts = true, grid = false
  var showStarts = false
  var body: some View {
    Canvas { ctx, size in
      let u = size.width / CGFloat(bounds.width)
      func box(_ x: Int, _ y: Int, _ width: Int = 1) -> CGRect {
        .init(x: CGFloat(x) * u, y: CGFloat(y) * u, width: CGFloat(width) * u, height: u)
      }
      let room = colors?.rooms[r.id ?? -1]
      func draw(_ tile: Int, _ x: Int, _ y: Int, actor: Bool = false, alpha: Bool = false) {
        guard w.art.indices.contains(tile) else { return }
        let unit = u / 8
        let ink = actor ? colors?.ink(tile, room: r.id ?? -1) : room?.rows[y]
        let graphic = actor ? nil : room?.details[y * r.columns + x]
        let palette = ink?.colors ?? SpriteImage.palette
        for (i, digit) in (graphic ?? w.art[tile]).enumerated() {
          let shade = digit.wholeNumberValue ?? 0
          if (alpha || ink?.sprite == true) && shade == 0 { continue }
          let rect = CGRect(
            x: CGFloat(x * 8 + i % 8) * unit, y: CGFloat(y * 8 + i / 8) * unit, width: unit + 0.08,
            height: unit + 0.08)
          ctx.fill(Path(rect), with: .color(palette[shade]))
        }
      }
      for (y, row) in r.rows.prefix(bounds.height).enumerated() {
        for (x, c) in row.prefix(bounds.width).enumerated() {
          let t = Int(String(c), radix: 32) ?? 0
          draw(t, x, y)
          if collision && [1, 7].contains(t) {
            ctx.fill(Path(box(x, y)), with: .color(.red.opacity(0.52)))
          }
          if grid {
            ctx.stroke(Path(box(x, y)), with: .color(.black.opacity(0.13)), lineWidth: 0.5)
          }
        }
      }
      if patrol { guides.drawMobs(&ctx, unit: u, placing: showStarts) }
      for a in r.objects ?? [] {
        draw(a.kind == "enemy" ? 36 : a.tile, a.x, a.y, actor: true, alpha: a.kind == "enemy")
        if a.definition == active || a.id == selected {
          ctx.stroke(
            Path(box(a.x, a.y)), with: .color(a.id == selected ? .pink : .cyan), lineWidth: 3)
        }
      }
      if portals { guides.drawPortals(&ctx, unit: u, icons: grid) }
    }.overlay(alignment: .topLeading) {
      if starts, let pos = r.spawn, let player {
        GeometryReader { g in
          let u = g.size.width / CGFloat(bounds.width)
          let rect = player.frame(pos[0], pos[1], u)
          player.image.frame(width: rect.width, height: rect.height)
            .overlay { RoundedRectangle(cornerRadius: u / 2).stroke(.blue, lineWidth: 2) }
            .offset(x: rect.minX, y: rect.minY)
        }
      }
    }.clipped()
  }
}

struct LinkedRoom: View {
  @ObservedObject var p: Project
  @State private var path = Set<Int>()
  @State private var hovered: Int?
  @FocusState private var gridFocus: Bool
  var body: some View {
    if let w = p.world, let r = p.level {
      let bounds = p.roomSize(r)
      let player = RoomSprite(p, w.definitions?.first { $0.kind == "player" })
      let placing = p.nav.tool == .place ? w.definitions?.first { $0.id == p.nav.placement } : nil
      let preview = placing?.kind == "player" ? player : RoomSprite(p, placing)
      let issue = placing.flatMap { p.placementIssue(p.cell, $0) }
      let guides = p.index.guides[p.room]
      let showStarts = placing?.kind == "enemy" && p.nav.patrols && !p.settings.actorsLocked
      let focus = p.nav.tool == .select ? hovered ?? p.cell : p.cell
      let note = guides.detail(
        at: focus, stride: r.columns, mobs: p.nav.patrols, portals: p.nav.portals)
      let selectedNote = guides.detail(
        at: p.cell, stride: r.columns, mobs: p.nav.patrols, portals: p.nav.portals)
      let detail =
        p.cellDescription(p.cell)
        + (placing.map { d in
          " · " + d.name + (d.kind == "enemy" ? " with two patrol cells" : "") + " · "
            + (issue ?? "Ready")
        } ?? "")
      VStack(alignment: .leading, spacing: 10) {
        HStack {
          Picker(
            "Room",
            selection: Binding(
              get: { p.room }, set: { p.choose("room:\(w.rooms[$0].id ?? $0)", open: true) })
          ) {
            ForEach(w.rooms.indices, id: \.self) { i in Text(w.rooms[i].name ?? "").tag(i) }
          }
          Text(r.scripted ? "Scripted actors" : "\(r.objects?.count ?? 0)/8 slots")
            .monospacedDigit()
        }
        Picker("Tool", selection: Binding(get: { p.nav.tool }, set: { p.setRoomTool($0) })) {
          ForEach(LibraryNavigation.Tool.allCases, id: \.self) {
            Text($0.rawValue).tag($0).disabled($0 == .place && p.placementBlock != nil)
          }
        }.labelsHidden().pickerStyle(.segmented)
        if p.nav.tool == .place {
          Picker(
            "Place",
            selection: Binding(get: { p.nav.placement ?? "" }, set: { p.startPlacement($0) })
          ) {
            Text("Select an object").tag("")
            ForEach(w.definitions ?? []) { d in Text(d.name).tag(d.id) }
          }
        }
        HStack {
          Toggle("Collision", isOn: $p.collisionVisible)
          Toggle(isOn: $p.nav.patrols) {
            Label {
              Text("Mobs")
            } icon: {
              Image(systemName: "pawprint.fill").foregroundStyle(.orange)
            }
          }.tint(.orange).help(
            "Striped areas show where mobs can move. Dots show valid starts when placing a mob.")
          Toggle(isOn: $p.nav.portals) {
            Label {
              Text("Portals")
            } icon: {
              Image(systemName: "arrow.right.circle.fill").foregroundStyle(.cyan)
            }
          }.tint(.cyan).help(
            "Show tiles leading to another room. Hover or use the arrow keys for details.")
          Toggle("Starts", isOn: $p.nav.starts)
          Spacer()
        }.controlSize(.small)
        HStack {
          Text("X \(focus % r.columns)  Y \(focus / r.columns)").monospacedDigit()
          if p.nav.patrols || p.nav.portals { Divider().frame(height: 12) }
          if note.isEmpty {
            if p.nav.patrols {
              Image(systemName: "pawprint.fill").foregroundStyle(.orange)
              Text(
                showStarts
                  ? "Dots show valid starts"
                  : "\(guides.mobs.count) mob\(guides.mobs.count == 1 ? "" : "s")")
            }
            if p.nav.portals {
              Image(systemName: "arrow.right.circle.fill").foregroundStyle(.cyan)
              Text("\(guides.portals.count) portal\(guides.portals.count == 1 ? "" : "s")")
            }
          } else {
            Text(note).lineLimit(1).help(note).allowsTightening(true)
          }
        }.font(.caption).frame(height: 16)
        if placing != nil {
          Text(detail + " · Space places, Esc stops").font(.caption).foregroundStyle(
            issue == nil ? Color.primary : .orange)
        }
        GeometryReader { g in
          let u = max(
            8,
            min(g.size.width / CGFloat(bounds.width), g.size.height / CGFloat(bounds.height))
              * p.zoom)
          ScrollView([.horizontal, .vertical]) {
            let x = p.cell % bounds.stride
            let y = p.cell / bounds.stride
            let onStart = p.nav.tool == .select && p.nav.starts && r.spawn == [x, y]
            let cursor =
              (onStart ? player : preview)?.frame(x, y, u)
              ?? CGRect(x: CGFloat(x) * u, y: CGFloat(y) * u, width: u, height: u)
            ZStack(alignment: .topLeading) {
              RoomImage(
                w: w, r: r, bounds: bounds, player: player, guides: guides, colors: p.index.colors,
                active: p.definition?.id,
                selected: p.selectedUse?.id,
                collision: p.collisionVisible, patrol: p.nav.patrols, portals: p.nav.portals,
                starts: p.nav.starts,
                grid: true, showStarts: showStarts)
              if let preview {
                preview.image.frame(width: cursor.width, height: cursor.height).opacity(0.75)
                  .offset(x: cursor.minX, y: cursor.minY)
              }
              Rectangle().stroke(
                p.nav.tool == .erase || issue != nil ? .red : .orange, lineWidth: 2
              ).frame(
                width: placing?.kind == "enemy" ? u * 3 : cursor.width, height: cursor.height
              )
              .offset(x: cursor.minX, y: cursor.minY)
              ForEach(Array(path), id: \.self) { i in
                Color.orange.opacity(0.45).frame(width: u, height: u).offset(
                  x: CGFloat(i % bounds.stride) * u, y: CGFloat(i / bounds.stride) * u)
              }
            }.frame(width: u * CGFloat(bounds.width), height: u * CGFloat(bounds.height))
              .clipped()
              .contentShape(Rectangle())
              .onContinuousHover { phase in
                if case .active(let pt) = phase, let i = pos(pt, u) {
                  if p.nav.tool == .select {
                    if hovered != i { hovered = i }
                  } else if p.cell != i {
                    p.cell = i
                  }
                } else {
                  hovered = nil
                }
              }
              .onChange(of: p.room) { hovered = nil }
              .onChange(of: p.nav.tool) { hovered = nil }
              .gesture(
                DragGesture(minimumDistance: 0).onChanged { v in
                  if let i = pos(v.location, u), p.nav.tool == .paint || p.nav.tool == .erase {
                    path.insert(i)
                  }
                }.onEnded { v in
                  gridFocus = true
                  if p.nav.tool == .erase {
                    defer { path = [] }
                    if path.count == 1, let i = path.first {
                      p.activateCell(i)
                    } else if !path.isEmpty {
                      // A drag removes terrain only. Removing an instance requires one explicit click.
                      let actors = Set((r.objects ?? []).map { $0.y * r.columns + $0.x })
                      let points = path.subtracting(actors).sorted().map { [$0, 0] }
                      if !points.isEmpty { p.stroke(points, erasing: true) }
                    }
                  } else if p.nav.tool == .paint {
                    if !path.isEmpty { p.stroke(path.sorted().map { [$0, p.nav.brush] }) }
                    path = []
                  } else if p.nav.tool == .select, p.nav.starts, let spawn = r.spawn,
                    player?.hit(v.location, spawn: spawn, unit: u) == true
                  {
                    p.activateCell(spawn[1] * r.columns + spawn[0])
                  } else if let i = pos(v.location, u) {
                    p.activateCell(i)
                  }
                }
              )
              .dropDestination(for: String.self) { items, pt in
                guard items.count == 1, let key = items.first, let e = p.index.entries[key],
                  e.kind == "object", let i = pos(pt, u)
                else { return false }
                p.activateCell(i, drop: e.key)
                return true
              }
              .modifier(
                GridCursor(
                  index: Binding(
                    get: { p.cell / bounds.stride * bounds.width + p.cell % bounds.stride },
                    set: {
                      hovered = nil
                      p.cell = $0 / bounds.width * bounds.stride + $0 % bounds.width
                    }),
                  columns: bounds.width, rows: bounds.height,
                  label: "\(r.name ?? "Room") · \(p.nav.tool.rawValue)",
                  detail: selectedNote.isEmpty ? detail : detail + " · " + selectedNote
                ) { p.activateCell(p.cell) }
              )
              .focused($gridFocus).onExitCommand {
                p.setRoomTool(.select)
              }
              .onChange(of: p.nav.tool) { if p.nav.tool == .place { gridFocus = true } }
              .onAppear { if p.nav.tool == .place { gridFocus = true } }
          }
        }
        if p.nav.tool == .erase {
          Text("Drag to erase terrain. Click an actor to review removing it.").font(.caption)
        }
        if p.nav.tool == .paint {
          ScrollView(.horizontal) {
            HStack {
              ForEach(0..<32, id: \.self) { i in
                Button {
                  p.nav.brush = i
                } label: {
                  SpriteImage(colors: w.art[i].compactMap(\.wholeNumberValue), ink: p.ink(i)).frame(
                    width: 26, height: 26
                  ).overlay { if i == p.nav.brush { Rectangle().stroke(.orange, lineWidth: 2) } }
                }.buttonStyle(.plain).accessibilityLabel("Tile \(i)")
              }
            }
          }
        }
        HStack {
          Toggle(
            "Lock actors",
            isOn: Binding(
              get: { p.settings.actorsLocked },
              set: { v in p.updateSettings { $0.actorsLocked = v } }))
          Toggle(
            "Lock terrain",
            isOn: Binding(
              get: { p.settings.terrainLocked },
              set: { v in p.updateSettings { $0.terrainLocked = v } }))
        }.controlSize(.small)
      }.padding(.horizontal, 10)
    }
  }
  func pos(_ point: CGPoint, _ u: CGFloat) -> Int? {
    guard let r = p.level else { return nil }
    let bounds = p.roomSize(r)
    guard point.x >= 0, point.y >= 0, point.x < u * CGFloat(bounds.width),
      point.y < u * CGFloat(bounds.height)
    else { return nil }
    return Int(point.y / u) * bounds.stride + Int(point.x / u)
  }
}

struct WorldCanvas: View {
  @ObservedObject var p: Project
  @State private var drag: Int?
  @State private var offset = CGSize.zero
  @State private var pan = CGSize.zero
  @State private var prior = CGSize.zero
  func origin(_ i: Int, _ r: Level) -> CGPoint {
    let large = p.world?.rooms.contains { $0.mapSize.scrolls } ?? false
    let pos =
      p.index.org.positions[String(r.id ?? i)] ?? [
        24 + (i % 3) * (large ? 364 : 244), 38 + (i / 3) * (large ? 376 : 236),
      ]
    let dx = drag == i ? offset.width : 0
    let dy = drag == i ? offset.height : 0
    return CGPoint(
      x: CGFloat(pos[0]) * p.zoom + dx + pan.width, y: CGFloat(pos[1]) * p.zoom + dy + pan.height)
  }
  func point(_ pt: CGPoint, _ x: Int, _ y: Int) -> CGPoint {
    CGPoint(x: pt.x + (CGFloat(x) * 10 + 5) * p.zoom, y: pt.y + (CGFloat(y) * 10 + 5) * p.zoom)
  }
  func arrange(_ i: Int, _ r: Level, _ dx: Int, _ dy: Int) {
    let pt = origin(i, r)
    let x = min(20000, max(0, Int(((pt.x - pan.width) / p.zoom).rounded()) + dx))
    let y = min(20000, max(0, Int(((pt.y - pan.height) / p.zoom).rounded()) + dy))
    p.handle {
      try p.organize("Arrange room") { $0.positions[String(r.id ?? i)] = [x, y] }
    }
  }
  var doors: [RoomGuides.Portal] {
    p.index.guides.flatMap(\.portals)
  }
  func title(_ door: RoomGuides.Portal, in world: World) -> String {
    let room = world.rooms[door.room].name ?? "Room"
    let label = door.instance.flatMap { p.index.placements[$0]?.label }
    return (label ?? room) + " → " + door.name
  }
  func follow(_ door: RoomGuides.Portal, in world: World) {
    if let instance = door.instance {
      p.reveal("instance:" + instance)
      p.nav.mode = .world
    } else {
      let room = world.rooms[door.room]
      p.reveal("room:\(room.id ?? door.room)")
      p.cell = Int(door.rect.midY) * room.columns + Int(door.rect.midX)
      p.nav.tool = .select
      p.nav.mode = .room
    }
  }
  func connection(_ use: RoomGuides.Portal, in w: World) -> some View {
    let j = use.destination
    let a = point(origin(use.room, w.rooms[use.room]), Int(use.rect.midX), Int(use.rect.midY))
    let b = point(origin(j, w.rooms[j]), use.arrival[0], use.arrival[1])
    let highlight = use.instance != nil && use.instance == p.selectedUse?.id
    let curve = CGPoint(
      x: (a.x + b.x) / 2,
      y: (a.y + b.y) / 2 + (a.x < b.x ? -1 : 1)
        * min(120, max(24, abs(b.x - a.x) / 3)))
    return ZStack(alignment: .topLeading) {
      Path { line in
        line.move(to: a)
        line.addQuadCurve(to: b, control: curve)
      }.stroke(
        highlight ? Color.orange : Color.cyan,
        style: StrokeStyle(lineWidth: highlight ? 3 : 1.5, dash: [6, 4])
      ).allowsHitTesting(false)
      Button {
        follow(use, in: w)
      } label: {
        Image(systemName: "arrow.right.circle.fill").foregroundStyle(
          highlight ? Color.orange : Color.cyan
        ).background(.black, in: Circle()).rotationEffect(
          .radians(atan2(curve.y - a.y, curve.x - a.x)))
      }.buttonStyle(.plain).position(a).accessibilityLabel(title(use, in: w)).help(
        title(use, in: w) + " · " + use.action)
    }.zIndex(highlight ? 1 : 0)
  }
  func roomCard(_ w: World, _ i: Int) -> some View {
    let r = w.rooms[i]
    let pt = origin(i, r)
    let id = "room:\(r.id ?? i)"
    let count = r.objects?.count ?? 0
    let exits = p.index.guides[i].portals.count
    let caption = (i == 0 ? "★ " : "") + (r.name ?? "") + " · " + String(count) + "/8"
    let bounds = p.roomSize(r)
    let content = RoomImage(
      w: w, r: r, bounds: bounds,
      player: RoomSprite(p, w.definitions?.first { $0.kind == "player" }),
      guides: p.index.guides[i], colors: p.index.colors, active: p.definition?.id,
      selected: p.selectedUse?.id,
      collision: p.collisionVisible, patrol: p.nav.patrols, portals: p.nav.portals,
      starts: p.nav.starts
    )
    .frame(width: CGFloat(bounds.width * 10) * p.zoom, height: CGFloat(bounds.height * 10) * p.zoom)
    .overlay { Rectangle().stroke(i == p.room ? Color.accentColor : .gray, lineWidth: 2) }
    .overlay(alignment: .topLeading) {
      Text(caption).font(.caption.bold()).padding(3).background(.regularMaterial).offset(y: -20)
    }
    return
      content
      .focusable().accessibilityElement(children: .ignore)
      .accessibilityLabel((i == 0 ? "Starting room " : "Room ") + (r.name ?? ""))
      .accessibilityValue("\(count) of 8 slots, \(exits) connections")
      .accessibilityAddTraits(.isButton)
      .accessibilityAction { p.choose(id, open: true) }
      .accessibilityAction(named: "Move left") { arrange(i, r, -20, 0) }
      .accessibilityAction(named: "Move right") { arrange(i, r, 20, 0) }
      .accessibilityAction(named: "Move up") { arrange(i, r, 0, -20) }
      .accessibilityAction(named: "Move down") { arrange(i, r, 0, 20) }
      .onKeyPress(.return) {
        p.choose(id, open: true)
        return .handled
      }
      .onKeyPress(.space) {
        p.choose(id)
        return .handled
      }
      .contentShape(Rectangle()).onTapGesture(count: 2) { p.choose(id, open: true) }
      .onTapGesture { p.choose(id) }.gesture(
        DragGesture(minimumDistance: 4).onChanged { v in
          drag = i
          offset = v.translation
        }.onEnded { _ in
          let final = origin(i, r)
          drag = nil
          offset = .zero
          let x = max(0, Int((final.x - pan.width) / p.zoom))
          let y = max(0, Int((final.y - pan.height) / p.zoom))
          p.handle {
            try p.organize("Arrange room") { $0.positions[String(r.id ?? i)] = [x, y] }
          }
        }
      ).offset(x: pt.x, y: pt.y)
  }
  var body: some View {
    if let w = p.world {
      GeometryReader { g in
        VStack {
          HStack {
            Toggle("Links", isOn: $p.nav.links)
            Toggle("Collision", isOn: $p.collisionVisible)
            Button("Fit") {
              pan = .zero
              prior = .zero
              let bounds = w.rooms.enumerated().map { i, r in
                let size = p.roomSize(r)
                return point(origin(i, r), size.width, size.height)
              }
              let width = (bounds.map(\.x).max() ?? 0) / p.zoom + 25
              let height = (bounds.map(\.y).max() ?? 0) / p.zoom + 25
              p.zoom = min(2.5, g.size.width / width, max(100, g.size.height - 110) / height)
            }
            Menu("Connections") {
              ForEach(doors) { use in
                Button(title(use, in: w)) { follow(use, in: w) }
              }
            }
          }
          ZStack(alignment: .topLeading) {
            Color(nsColor: .underPageBackgroundColor).contentShape(Rectangle())
              .onTapGesture {
                p.nav.selected = ""
                p.nav.peers = []
              }
              .gesture(
                DragGesture().onChanged { v in
                  pan = CGSize(
                    width: prior.width + v.translation.width,
                    height: prior.height + v.translation.height)
                }.onEnded { _ in prior = pan })
            ForEach(w.rooms.indices, id: \.self) { i in
              roomCard(w, i)
            }
            if p.nav.links {
              ForEach(doors) { use in connection(use, in: w) }
            }
          }.clipped()
          Text("Drag the background to pan. Drag a room to arrange it. Double-click to open.").font(
            .caption)
        }.padding(8)
      }
    }
  }
}
