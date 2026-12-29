// SPDX-License-Identifier: MIT
import SwiftUI

enum SpriteTool: String, CaseIterable {
  case pencil = "Pencil"
  case fill = "Fill"
  case sample = "Pick"
  case select = "Select"
  var symbol: String {
    switch self {
    case .pencil: "pencil"
    case .fill: "paintbrush.fill"
    case .sample: "eyedropper"
    case .select: "rectangle.dashed"
    }
  }
  var help: String {
    switch self {
    case .pencil: "Draw a stroke. Undo removes the entire stroke."
    case .fill: "Fill connected pixels of the same color within the selection."
    case .sample: "Pick a color from the sprite, then return to Pencil."
    case .select: "Drag a rectangle to limit drawing to those pixels. Escape clears it."
    }
  }
}

enum PixelBrush {
  // Pointer events can be many cells apart during a fast drag.
  static func line(from a: Int, to b: Int, width: Int) -> [Int] {
    let x = a % width
    let y = a / width
    let dx = b % width - x
    let dy = b / width - y
    let steps = max(abs(dx), abs(dy))
    guard steps > 0 else { return [a] }
    return (0...steps).map { step in
      let t = Double(step) / Double(steps)
      let px = x + Int((Double(dx) * t).rounded())
      let py = y + Int((Double(dy) * t).rounded())
      return py * width + px
    }
  }

  static func region(_ seed: Int, pixels: [Int], width: Int, selection: Set<Int>) -> Set<Int> {
    guard width > 0, pixels.indices.contains(seed) else { return [] }
    var todo = [seed]
    var found = Set<Int>()
    while let i = todo.popLast() {
      guard pixels.indices.contains(i), pixels[i] == pixels[seed],
        selection.isEmpty || selection.contains(i), found.insert(i).inserted
      else { continue }
      if i % width != 0 { todo.append(i - 1) }
      if i % width + 1 < width { todo.append(i + 1) }
      todo.append(i - width)
      todo.append(i + width)
    }
    return found
  }
}

/// The same manual action serves pointer strokes, keyboard painting and flood fill.
extension Project {
  func drawPixels(_ indices: Set<Int>, shade: Int) throws {
    try ensureStudio(pending == nil && (0...3).contains(shade))
    let current = try pixels(tile)
    try ensureStudio(indices.allSatisfy(current.indices.contains))
    let changes = indices.filter {
      current[$0] != shade && (selectedPixels.isEmpty || selectedPixels.contains($0))
    }
    guard !changes.isEmpty else { return }
    let edit = try artChange(tile: tile, points: changes.sorted().map { [$0, shade] })
    try apply(edit, reviewed: false)
    if pose(tile) != nil { status = edit.description }
  }
}

struct PaletteColor: Equatable {
  var red, green, blue: Int
  init(_ word: UInt16) {
    red = Int(word & 31)
    green = Int((word >> 5) & 31)
    blue = Int((word >> 10) & 31)
  }
  init?(hex: String) {
    var value = hex.trimmingCharacters(in: .whitespacesAndNewlines)
    if value.first == "#" { value.removeFirst() }
    guard value.count == 6, value.allSatisfy(\.isHexDigit),
      let rgb = Int(value, radix: 16)
    else { return nil }
    func quantize(_ v: Int) -> Int { ((v & 255) * 31 + 127) / 255 }
    red = quantize(rgb >> 16)
    green = quantize(rgb >> 8)
    blue = quantize(rgb)
  }
  var word: UInt16 { UInt16(red | green << 5 | blue << 10) }
  var color: Color { Ink.rgb(word) }
  var hex: String {
    let c = [red, green, blue].map { ($0 << 3) | ($0 >> 2) }
    return String(format: "#%02X%02X%02X", c[0], c[1], c[2])
  }
}

/// Bind a popover to exactly one color in the draft that opened it.
struct PaletteEdit: Identifiable {
  let id = UUID()
  let epoch: UUID
  let revision: UInt64
  let tile, bank, slot: Int
  let selection: String
  let original: PaletteColor
  let scope: String
  var offset: Int { bank * 8 + slot * 2 }

  @MainActor init(_ p: Project, slot: Int) throws {
    let ink = p.ink(p.tile)
    guard let index = ink.bankIndex, (0..<4).contains(slot), !(ink.sprite && slot == 0),
      let data = p.files[GameColors.file], data.count == 128
    else { throw StudioError("Select an editable color. Sprite slot zero is transparent.") }
    let at = index * 8 + slot * 2
    epoch = p.epoch
    revision = p.revision
    selection = p.nav.selected
    tile = p.tile
    bank = index
    self.slot = slot
    original = PaletteColor(UInt16(data[at]) | UInt16(data[at + 1]) << 8)
    if ink.sprite {
      let assignments = p.index.colors?.objects ?? [:]
      let matches: (Int) -> Bool = { assignments[String($0)] == index - 8 }
      let poses = p.poses.filter { matches($0.tiles[0]) }.map(\.name)
      let sprites = (p.world?.sprites ?? []).filter { s in
        s.tiles.contains(where: matches)
          && !p.poses.contains { $0.tiles.elementsEqual(s.tiles) }
      }.map(\.name)
      let names = poses + sprites
      scope =
        names.isEmpty
        ? "Changes every sprite using this palette."
        : "Recolors all sprites in this palette, including " + names.joined(separator: ", ")
    } else {
      let rooms = (p.world?.rooms ?? []).compactMap { room -> String? in
        guard let id = room.id, let rows = p.index.colors?.rooms[id]?.rows,
          rows.contains(where: { $0.bankIndex == index })
        else { return nil }
        return room.name
      }
      scope =
        rooms.isEmpty
        ? "Changes every tile using this background palette."
        : "Recolors backgrounds in " + rooms.joined(separator: ", ")
    }
  }

  @MainActor func apply(_ color: PaletteColor, to p: Project) throws {
    guard p.epoch == epoch, p.revision == revision, p.nav.selected == selection, p.tile == tile,
      p.ink(tile).bankIndex == bank, p.pending == nil,
      var bytes = p.files[GameColors.file], bytes.count == 128
    else { throw StudioError("The artwork changed. Open the color picker again.") }
    try ensureStudio([color.red, color.green, color.blue].allSatisfy { (0...31).contains($0) })
    guard color != original else { return }
    let word = color.word
    bytes[offset] = UInt8(truncatingIfNeeded: word)
    bytes[offset + 1] = (bytes[offset + 1] & 0x80) | UInt8(word >> 8)
    try p.apply(
      p.change(
        "Change \(p.ink(tile).label) color \(slot)", [GameColors.file: bytes], details: scope))
  }
}

/// Preview inside the canvas. Only Use Color creates an undo step.
struct SpriteColorEditor: View {
  let edit: PaletteEdit
  @Binding var value: PaletteColor
  let commit: () -> Void
  @State private var hex = ""
  @Environment(\.dismiss) private var dismiss

  private static let presets = [
    "FFFFFF", "C6D6E7", "879CB5", "475273", "211A39", "000000", "91523A", "FFBF8C",
    "FF455A", "FF8C39", "FFE763", "8CDE5A", "21CEAD", "42B5FF", "7852EF", "E752B5",
    "942142", "CE5208", "C69210", "218452", "107B94", "214AA5", "522994", "943A73",
  ].compactMap { PaletteColor(hex: $0) }

  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      HStack {
        Text("Edit Color").font(.headline)
        Spacer()
        Text("RGB555").font(.caption).foregroundStyle(.secondary)
      }
      HStack(spacing: 8) {
        RoundedRectangle(cornerRadius: 6).fill(edit.original.color).frame(width: 36, height: 32)
        Image(systemName: "arrow.right").foregroundStyle(.secondary)
        RoundedRectangle(cornerRadius: 6).fill(value.color).frame(width: 54, height: 32)
        Spacer()
        TextField("#RRGGBB", text: $hex).textFieldStyle(.roundedBorder)
          .font(.body.monospaced()).frame(width: 96)
          .accessibilityLabel("Hex color")
          .onChange(of: hex) {
            if let next = PaletteColor(hex: hex) { value = next }
          }
      }
      LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 5), count: 8), spacing: 5)
      {
        ForEach(Self.presets, id: \.word) { preset in
          Button {
            set(preset)
          } label: {
            RoundedRectangle(cornerRadius: 5).fill(preset.color).frame(height: 26)
              .overlay(RoundedRectangle(cornerRadius: 5).strokeBorder(.primary.opacity(0.15)))
              .overlay {
                if value == preset {
                  Image(systemName: "checkmark").fontWeight(.bold).foregroundStyle(.white)
                    .shadow(color: .black, radius: 1)
                }
              }
          }.buttonStyle(.plain).accessibilityLabel(preset.hex).help(preset.hex)
        }
      }
      VStack(spacing: 4) {
        channel("Red", .red, \.red)
        channel("Green", .green, \.green)
        channel("Blue", .blue, \.blue)
      }
      if PaletteColor(hex: hex) == nil {
        Text("Enter six hex digits, like #FF455A.").foregroundStyle(.red).font(.caption)
      } else {
        Text("In game  \(value.hex)").monospacedDigit().font(.caption).foregroundStyle(.secondary)
      }
      Divider()
      ScrollView {
        Text(edit.scope).font(.callout).fixedSize(horizontal: false, vertical: true)
          .frame(maxWidth: .infinity, alignment: .leading)
      }.frame(height: 56)
      HStack {
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Spacer()
        Button("Use Color") {
          commit()
          dismiss()
        }
        .keyboardShortcut(.defaultAction)
        .disabled(PaletteColor(hex: hex) == nil || value == edit.original)
      }
    }.padding(16).frame(width: 322)
      .onAppear { hex = value.hex }
  }

  private func set(_ color: PaletteColor) {
    value = color
    hex = color.hex
  }

  private func channel(_ label: String, _ tint: Color, _ key: WritableKeyPath<PaletteColor, Int>)
    -> some View
  {
    let binding = Binding<Double>(
      get: { Double(value[keyPath: key]) },
      set: { level in
        var color = value
        color[keyPath: key] = Int(level.rounded())
        set(color)
      })
    return HStack {
      Text(label).frame(width: 40, alignment: .leading)
      Slider(value: binding, in: 0...31, step: 1).tint(tint).accessibilityLabel(label)
      Text(String(value[keyPath: key])).monospacedDigit().frame(width: 24, alignment: .trailing)
    }
  }
}

/// Keep mouse tracking on the grid in the scrolling canvas. Coordinates are in
/// logical points from the top left, including when the canvas is zoomed.
struct SpritePointer: NSViewRepresentable {
  enum Phase { case down, drag, up }
  let input: (CGPoint, Phase) -> Void

  final class Surface: NSView {
    var input: ((CGPoint, Phase) -> Void)?
    override var isFlipped: Bool { true }

    override func resetCursorRects() {
      super.resetCursorRects()
      addCursorRect(visibleRect, cursor: .crosshair)
    }
    override func mouseDown(with event: NSEvent) { send(event, .down) }
    override func mouseDragged(with event: NSEvent) { send(event, .drag) }
    override func mouseUp(with event: NSEvent) { send(event, .up) }
    private func send(_ event: NSEvent, _ phase: Phase) {
      input?(convert(event.locationInWindow, from: nil), phase)
    }
  }
  func makeNSView(context: Context) -> Surface { Surface() }
  func updateNSView(_ view: Surface, context: Context) { view.input = input }
}
