// SPDX-License-Identifier: MIT
import SwiftUI

struct GridCursor: ViewModifier {
  @Binding var index: Int
  let columns, rows: Int
  let label: String
  var detail: String = ""
  let action: () -> Void
  func body(content: Content) -> some View {
    content.focusable().accessibilityElement(children: .ignore)
      .accessibilityLabel(label)
      .accessibilityValue("Column \(index%columns), row \(index/columns) " + detail)
      .accessibilityHint("Arrow keys move. Space or Return activates the current cell.")
      .accessibilityAction { action() }
      .accessibilityAdjustableAction { direction in
        index = min(columns * rows - 1, max(0, index + (direction == .increment ? 1 : -1)))
      }
      .onKeyPress(keys: [.upArrow, .downArrow, .leftArrow, .rightArrow, .space, .return]) { key in
        switch key.key {
        case .upArrow: if index >= columns { index -= columns }
        case .downArrow: if index + columns < columns * rows { index += columns }
        case .leftArrow: if index % columns > 0 { index -= 1 }
        case .rightArrow: if index % columns < columns - 1 { index += 1 }
        default: action()
        }
        return .handled
      }
  }
}

struct MapCanvas: View {
  @ObservedObject var project: Project
  @State private var path = [Int]()
  @State private var tiles = [[Int]]()
  @State private var brush = 1
  @State private var painting = false
  @State private var showActors = true

  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      if let w = project.world, let room = project.level {
        Picker(
          "Room",
          selection: Binding(
            get: { project.room },
            set: {
              project.room = $0
              project.slot = -1
            })
        ) {
          ForEach(w.rooms.indices, id: \.self) { i in Text(w.rooms[i].name ?? "Start").tag(i) }
        }
        HStack {
          Picker("", selection: $painting) {
            Text("Select").tag(false)
            Text("Paint").tag(true)
          }.labelsHidden().pickerStyle(.segmented).frame(width: 145)
          Toggle("Actors", isOn: $showActors)
          if project.files[collisionFile] == nil { Toggle("Lock terrain", isOn: $project.locked) }
        }
        ScrollView([.horizontal, .vertical]) {
          let u = 24 * project.zoom
          ZStack(alignment: .topLeading) {
            Canvas { context, _ in
              for (y, row) in room.rows.enumerated() {
                for (x, digit) in row.enumerated() {
                  let id = Int(String(digit), radix: 32) ?? 0
                  let rect = CGRect(x: CGFloat(x) * u, y: CGFloat(y) * u, width: u, height: u)
                  if project.terrainVisible && tiles.indices.contains(id) {
                    let d = u / 8
                    for (offset, color) in tiles[id].prefix(64).enumerated()
                    where SpriteImage.palette.indices.contains(color) {
                      let part = CGRect(
                        x: rect.minX + CGFloat(offset % 8) * d,
                        y: rect.minY + CGFloat(offset / 8) * d, width: d + 0.1, height: d + 0.1)
                      context.fill(Path(part), with: .color(SpriteImage.palette[color]))
                    }
                  }
                  if project.collisionVisible, let mask = project.files[collisionFile],
                    mask.count == 721, (0...1).contains(project.room),
                    mask[project.room * 360 + y * 20 + x] == 49
                  {
                    context.fill(Path(rect), with: .color(.red.opacity(0.45)))
                  }
                  if project.cell == y * 20 + x {
                    context.stroke(Path(rect), with: .color(.orange), lineWidth: 2)
                  }
                  context.stroke(Path(rect), with: .color(.black.opacity(0.15)), lineWidth: 0.4)
                  if path.contains(y * 20 + x) {
                    context.fill(Path(rect), with: .color(.orange.opacity(0.6)))
                  }
                }
              }
            }
            if showActors {
              ForEach(Array((room.objects ?? []).enumerated()), id: \.offset) { idx, obj in
                let sprite = obj.kind == "enemy" ? 36 : obj.tile
                if tiles.indices.contains(sprite) {
                  SpriteImage(colors: tiles[sprite]).frame(width: u, height: u)
                    .overlay {
                      if project.slot == idx { Rectangle().stroke(.orange, lineWidth: 2) }
                    }
                    .offset(x: CGFloat(obj.x) * u, y: CGFloat(obj.y) * u)
                }
                if project.slot == idx && obj.kind == "enemy" {
                  Rectangle().stroke(.orange, style: StrokeStyle(lineWidth: 2, dash: [5, 3]))
                    .frame(width: 3 * u, height: u).offset(
                      x: CGFloat(obj.x) * u, y: CGFloat(obj.y) * u)
                }
              }
            }
          }.frame(width: u * 20, height: u * 18)
            .contentShape(Rectangle()).gesture(
              DragGesture(minimumDistance: 0).onChanged { p in
                guard p.location.x >= 0, p.location.y >= 0, p.location.x < u * 20,
                  p.location.y < u * 18
                else { return }
                let x = Int(p.location.x / u)
                let y = Int(p.location.y / u)
                if painting {
                  if !path.contains(y * 20 + x) { path.append(y * 20 + x) }
                } else {
                  project.cell = y * 20 + x
                  project.slot =
                    showActors ? room.objects?.firstIndex { $0.x == x && $0.y == y } ?? -1 : -1
                }
              }.onEnded { _ in
                if painting && !path.isEmpty { project.stroke(path.map { [$0, brush] }) }
                path = []
              }
            )
            .modifier(
              GridCursor(
                index: $project.cell, columns: 20, rows: 18,
                label: "Room grid, \(painting ? "paint tile \(brush)" : "select object")"
              ) {
                if painting {
                  project.stroke([[project.cell, brush]])
                } else {
                  project.slot =
                    showActors
                    ? room.objects?.firstIndex {
                      $0.x == project.cell % 20 && $0.y == project.cell / 20
                    } ?? -1 : -1
                }
              })
        }
        HStack {
          Text("Tiles")
          ScrollView(.horizontal) {
            HStack {
              ForEach(0..<min(tiles.count, 32), id: \.self) { i in
                Button {
                  brush = i
                  painting = true
                } label: {
                  SpriteImage(colors: tiles[i]).frame(width: 30, height: 30)
                    .overlay { if brush == i { Rectangle().stroke(.orange, lineWidth: 2) } }
                }.buttonStyle(.plain).disabled(w.art.isEmpty && i == 2)
                  .accessibilityLabel("Tile \(i)")
              }
            }
          }
        }
      } else {
        ContentUnavailableView("Room data unavailable", systemImage: "square.dashed")
      }
    }.padding().task(id: project.revision) {
      if let w = project.world, !w.art.isEmpty {
        tiles = w.art.map { $0.compactMap(\.wholeNumberValue) }
      } else {
        project.handle { tiles = try (0...7).map { try project.pixels($0) } }
      }
    }
  }
}

struct ArtCanvas: View {
  @ObservedObject var project: Project
  @State private var pixels = [Int]()
  @State private var cursor = 0
  @State private var shade = 3
  @State private var select = true
  @State private var stroke = Set<Int>()
  private var ink: Ink { project.picture != nil ? .monochrome : project.ink(project.tile) }
  private var width: Int { project.artWidth }
  private var height: Int { project.artHeight }
  private var label: String {
    project.metasprite == nil
      ? "Frame \(project.tile)" : "Pose \(project.tile+1) of \(project.lastFrame+1)"
  }
  var body: some View {
    VStack(spacing: 14) {
      HStack {
        Group {
          if let picture = project.picture {
            Text(picture.dimensions + " px").monospacedDigit()
          } else if project.poses.isEmpty {
            Stepper(label, value: $project.tile, in: 0...project.lastFrame)
          } else {
            Picker("Sprite", selection: $project.tile) {
              SwiftUI.Section("16 × 16") {
                ForEach(72...project.lastFrame, id: \.self) { n in
                  Text(project.artLabel(n)).tag(n)
                }
              }
              SwiftUI.Section("8 × 8") {
                ForEach(0..<72, id: \.self) { n in Text(project.artLabel(n)).tag(n) }
              }
            }
          }
        }
        .onChange(of: project.tile) { project.selectedPixels = [] }
        Picker("Tool", selection: $select) {
          Text("Select").tag(true)
          Text("Draw").tag(false)
        }
        .pickerStyle(.segmented)
        Button("Clear Selection") { project.selectedPixels = [] }
      }
      ScrollView([.horizontal, .vertical]) {
        pixelGrid
      }
      HStack {
        ForEach(0..<4, id: \.self) { n in
          Button {
            shade = n
            select = false
          } label: {
            Group {
              if ink.sprite && n == 0 {
                TransparencyGrid(size: 5).clipShape(Circle())
              } else {
                Circle().fill(ink.colors[n])
              }
            }.frame(width: 32, height: 32)
              .overlay(Circle().stroke(shade == n ? Color.orange : Color.secondary, lineWidth: 2))
          }.buttonStyle(.plain)
            .accessibilityLabel(ink.sprite && n == 0 ? "Transparent" : "Shade \(n)")
            .help(ink.sprite && n == 0 ? "Transparent · erase" : "Shade \(n)")
        }
        if !ink.label.isEmpty {
          Text(ink.label).font(.caption).foregroundStyle(.secondary)
            .help("Game Boy Color palette used for this preview. Drawing edits the color index.")
        }
        Spacer()
        Text(
          "\(project.selectedPixels.isEmpty ? width * height : project.selectedPixels.count) pixels in scope"
        )
      }
    }.padding().onAppear { if project.picture != nil { select = false } }.task(
      id: "\(project.nav.selected)-\(project.tile)-\(project.revision)"
    ) {
      cursor = min(cursor, width * height - 1)
      stroke = []
      project.handle { pixels = try project.pixels(project.tile) }
    }
  }

  private var cellSize: CGFloat {
    let side = Double(max(width, height))
    return CGFloat(max(18, 352 / side) * project.zoom)
  }

  private var previewPixels: [Int] {
    if stroke.isEmpty { return pixels }
    var result = pixels
    for index in stroke where result.indices.contains(index) { result[index] = shade }
    return result
  }

  private var pixelGrid: some View {
    let u = cellSize
    let tone = pixels.indices.contains(cursor) ? String(pixels[cursor]) : "unknown"
    return ZStack(alignment: .topLeading) {
      SpriteImage(colors: previewPixels, columns: width, ink: ink)
        .background { if ink.sprite { TransparencyGrid(size: max(6, u / 2)) } }
      if project.guides, let w = project.world, w.art.count == 72,
        (32...35).contains(project.tile)
      {
        let n = max(1, min(4, w.frames))
        SpriteImage(
          colors: w.art[32 + (project.tile - 32 + n - 1) % n].compactMap(\.wholeNumberValue),
          ink: ink
        )
        .opacity(0.28).allowsHitTesting(false)
      }
      ForEach(0..<(width * height), id: \.self) { i in
        let marked = project.selectedPixels.contains(i)
        let outline: Color = i == cursor ? .blue : marked ? .orange : .black.opacity(0.2)
        Rectangle().fill(Color.clear)
          .overlay(
            Rectangle().strokeBorder(outline, lineWidth: marked ? 2 : 0.5)
          )
          .frame(width: u, height: u).offset(x: CGFloat(i % width) * u, y: CGFloat(i / width) * u)
      }
      if project.guides, let hitbox = project.metasprite?.hitbox {
        Rectangle().strokeBorder(Color.pink, style: StrokeStyle(lineWidth: 2, dash: [5, 2]))
          .frame(width: CGFloat(hitbox[2]) * u, height: CGFloat(hitbox[3]) * u)
          .offset(x: CGFloat(hitbox[0]) * u, y: CGFloat(hitbox[1]) * u)
          .allowsHitTesting(false)
      }
    }
    .frame(width: CGFloat(width) * u, height: CGFloat(height) * u)
    .contentShape(Rectangle())
    .gesture(paintGesture)
    .modifier(
      GridCursor(
        index: $cursor, columns: width, rows: height, label: "Sprite grid, shade \(tone)",
        action: activatePixel))
  }

  private func cell(_ p: CGPoint) -> Int {
    min(height - 1, max(0, Int(p.y / cellSize))) * width
      + min(width - 1, max(0, Int(p.x / cellSize)))
  }

  private var paintGesture: some Gesture {
    DragGesture(minimumDistance: 0).onChanged { g in
      let a = cell(g.startLocation)
      let b = cell(g.location)
      cursor = b
      if select {
        let columns = min(a % width, b % width)...max(a % width, b % width)
        let rows = min(a / width, b / width)...max(a / width, b / width)
        project.selectedPixels = Set(
          (0..<(width * height)).filter {
            columns.contains($0 % width) && rows.contains($0 / width)
          })
      } else if project.selectedPixels.isEmpty || project.selectedPixels.contains(b) {
        stroke.insert(b)
      }
    }.onEnded { _ in
      if !select && !stroke.isEmpty { paint(stroke) }
      stroke = []
    }
  }

  private func activatePixel() {
    if select {
      if !project.selectedPixels.insert(cursor).inserted { project.selectedPixels.remove(cursor) }
    } else if project.selectedPixels.isEmpty || project.selectedPixels.contains(cursor) {
      paint([cursor])
    }
  }

  private func paint(_ indices: Set<Int>) {
    project.handle {
      let change = try project.artChange(tile: project.tile, points: indices.map { [$0, shade] })
      if project.linked && project.picture == nil {
        project.pending = change
      } else {
        try project.apply(change, reviewed: false)
      }
    }
  }
}

struct ItemInspector: View {
  @ObservedObject var project: Project
  var body: some View {
    if project.section == .room, let room = project.level {
      if project.files[collisionFile] != nil { LayerInspector(p: project) }
      if let data = project.files[guardFile], let rules = try? GuardRules(data) {
        GuardInspector(project: project, rules: rules)
      }
      Picker("Placement", selection: $project.slot) {
        Text("Terrain").tag(-1)
        ForEach(Array((room.objects ?? []).enumerated()), id: \.offset) { i, obj in
          let name = project.hasRules ? RuleFields.name(obj.kind) : obj.kind.capitalized
          Text("\(name) (\(obj.x), \(obj.y))").tag(i)
        }
      }
      if let actor = project.actor {
        if let selection = project.ruleSelection {
          RuleInspector(project: project, selection: selection)
        }
        if actor.kind == "enemy" && project.files[guardFile] == nil {
          Text("Patrol \(actor.x)–\(actor.x+2) · row \(actor.y)").font(.headline)
          Stepper(
            "Column \(actor.x)",
            value: Binding(
              get: { actor.x },
              set: { x in
                project.handle {
                  try project.apply(project.move(x, room: project.room, slot: project.slot))
                }
              }), in: 0...17)
          Button("Ask Codex About This Sentry…") { project.askMove() }
          Text("Frames 36–37 and Room::drone are shared. Moving one sentry leaves these unchanged.")
            .font(.callout)
          Button("Find Usages") {
            project.tile = 36
            project.section = .art
          }
          Button("Edit Patrol Rule") {
            project.source = "src/game.rs"
            project.selectedLink = SourceLink(
              file: project.source, symbol: "Room::drone", anchor: "fn drone(")
            project.section = .code
          }
        }
        if !actor.target.isEmpty { Text("Leads to \(actor.target)") }
      } else {
        Text("Tile (\(project.cell%20), \(project.cell/20))")
      }
    }
    if project.section == .art {
      if let actor = project.metasprite { MetaspriteInspector(project: project, actor: actor) }
      if project.poses.isEmpty, let w = project.world, w.art.count == 72 {
        AnimationPanel(p: project, world: w)
      }
      if let pose = project.pose(project.tile) {
        Text("16 × 16 · " + pose.name).bold()
        Text("Shared tiles " + pose.tiles.map(String.init).joined(separator: ", "))
      }
      Button(
        project.metasprite == nil && project.pose(project.tile) == nil
          ? "Export Frame as PNG…" : "Export Pose as PNG…"
      ) {
        project.handle {
          let data = try project.exportFrame()
          let save = NSSavePanel()
          save.nameFieldStringValue = project.artLabel(project.tile) + ".png"
          save.message =
            "Save a \(project.artWidth) × \(project.artHeight) grayscale image without guides. Choose a new filename."
          guard save.runModal() == .OK, let url = save.url else { return }
          try PrivateFiles.write(data, at: url)
          project.status = "Exported \(url.lastPathComponent)"
        }
      }
      Button("Ask Codex About Selection…") { project.askArt() }
      if project.poses.isEmpty, project.tile == 36 || project.tile == 37, let w = project.world {
        Text("\(w.sentries.count) shared uses").bold()
        ForEach(w.sentries, id: \.self) { Text($0).font(.caption) }
      }
    }
  }
}

private struct MetaspriteInspector: View {
  @ObservedObject var project: Project
  let actor: Metasprite
  @State private var left = false
  @State private var playing = true

  private func edit(_ title: String, _ update: (inout Metasprite) throws -> Void) {
    project.handle {
      var next = actor
      try update(&next)
      try project.apply(project.characterChange(next, title), reviewed: false)
    }
  }

  private func box(_ name: String, _ index: Int, _ range: ClosedRange<Int>) -> some View {
    Stepper(
      "\(name)  \(actor.hitbox[index])",
      value: Binding(
        get: { actor.hitbox[index] },
        set: { value in edit("Adjust hitbox") { $0.hitbox[index] = value } }), in: range)
  }

  var body: some View {
    Text("Walk cycle").font(.headline)
    HStack {
      TimelineView(.animation(minimumInterval: 1 / 60, paused: !playing)) { t in
        let phase = Int(t.date.timeIntervalSinceReferenceDate * 60) / actor.ticks
        let pose = playing ? phase % actor.frames.count : min(project.tile, actor.frames.count - 1)
        SpriteImage(colors: actor.shades(pose), columns: actor.width)
          .scaleEffect(x: left ? -1 : 1, y: 1)
          .frame(width: 88, height: 88)
          .accessibilityLabel("Character preview")
      }
      VStack(alignment: .leading) {
        Toggle("Animate", isOn: $playing)
        Toggle("Face left", isOn: $left)
      }
    }
    HStack {
      Button("Duplicate") {
        edit("Duplicate pose") { $0.frames.insert($0.frames[project.tile], at: project.tile + 1) }
        if project.lastFrame == actor.frames.count { project.tile += 1 }
      }.disabled(actor.frames.count == actor.maxFrames)
      Button("Remove") {
        edit("Remove pose") { $0.frames.remove(at: project.tile) }
      }.disabled(actor.frames.count == 1)
    }
    Stepper(
      "\(actor.ticks) ticks per pose",
      value: Binding(
        get: { actor.ticks }, set: { n in edit("Set walk speed") { $0.ticks = n } }), in: 1...255)
    Divider()
    Text("Frame size").font(.headline)
    Stepper(
      "Width  \(actor.width) px",
      value: Binding(
        get: { actor.width },
        set: { w in edit("Resize all poses") { try $0.resize(w, actor.height) } }),
      in: 8...80, step: 8)
    Stepper(
      "Height  \(actor.height) px",
      value: Binding(
        get: { actor.height },
        set: { h in edit("Resize all poses") { try $0.resize(actor.width, h) } }),
      in: 8...144, step: 8)
    Text("Resizing centers all poses. Shrinking crops their edges. Shade 0 is transparent.").font(
      .caption)
    Text("\(actor.slots) of 40 sprites · \(actor.width / 8) of 10 per line")
    Text("\(actor.frames.count) of \(actor.maxFrames) poses with mirrors").font(.caption)
    if actor.slots == 40 || actor.width == 80 {
      Label(
        "At the hardware limit. Overlapping sprites may disappear.",
        systemImage: "exclamationmark.triangle")
    } else if actor.slots > 4 {
      Label(
        "Large poses can slow scrolling. Test movement in the emulator.",
        systemImage: "exclamationmark.triangle")
    }
    Divider()
    Toggle("Show collision box", isOn: $project.guides)
    box("Left", 0, 0...(actor.width - actor.hitbox[2]))
    box("Top", 1, 0...(actor.height - actor.hitbox[3]))
    box("Width", 2, 1...(actor.width - actor.hitbox[0]))
    box("Height", 3, 1...(actor.height - actor.hitbox[1]))
    Divider()
  }
}
