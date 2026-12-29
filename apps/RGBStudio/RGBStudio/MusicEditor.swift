// SPDX-License-Identifier: MIT
import SwiftUI

enum Pitch {
  static let names = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"]
  static func label(_ index: Int) -> String { names[index % 12] + String(index / 12 - 1) }
  static func period(_ index: Int, _ ch: Int) -> Int {
    max(
      0,
      min(
        2047,
        Int(
          (2048 - (ch == 2 ? 65536.0 : 131072.0) / (440 * pow(2, Double(index - 69) / 12)))
            .rounded())))
  }
  static func note(_ p: Int, _ ch: Int) -> Int {
    max(
      0,
      min(
        127,
        Int((69 + 12 * log2((ch == 2 ? 65536.0 : 131072.0) / Double(2048 - p) / 440)).rounded())))
  }
}

struct MusicEditor: View {
  @ObservedObject var p: Project
  let b: AudioBook
  let s: SongAsset
  @ObservedObject var output: Audition
  @State private var order = 0
  @State private var row = 0
  @State private var end = 0
  @State private var channel = 0
  @State private var instrument = ""
  @State private var octave = 4
  @State private var tracker = false
  @State private var guides = true
  @State private var mute = 0
  @State private var solo = false
  @State private var loop = false
  @State private var clip = [MusicCell]()
  @State private var width = 1
  @State private var drag: (Int, Int, Int)?
  @FocusState private var editing: Bool
  var position: Int { min(order, s.order.count - 1) }
  var pattern: Int { s.patterns.firstIndex { $0.id == s.order[position] } ?? 0 }
  var part: Pattern { s.patterns[pattern] }
  var voice: Voice? {
    s.instruments.first { $0.id == instrument && $0.channel == channel }
      ?? s.instruments.first { $0.channel == channel }
  }
  var selection: ClosedRange<Int> { min(row, end)...max(row, end) }
  var offset: Int { (position * 64 + row) * s.tempo }
  var mask: Int { solo ? (1 << channel) : 15 ^ mute }
  func edit(_ title: String, _ change: (inout SongAsset) -> Void) {
    guard let i = b.songs.firstIndex(where: { $0.id == s.id }) else { return }
    var book = b
    change(&book.songs[i])
    output.stop()
    p.handle { try p.audioEdit(title, book) }
  }
  func move(_ r: Int, _ c: Int, extend: Bool = false) {
    channel = c
    if extend {
      end = r
    } else {
      row = r
      end = r
    }
    if let id = part.cells.first(where: { $0.row == r && $0.channel == c })?.instrument {
      instrument = id
    }
    editing = true
  }
  func confirm(_ count: Int) -> Bool {
    if count == 0 { return true }
    let a = NSAlert()
    a.messageText = "Replace \(count) occupied cells?"
    a.informativeText = "This edits every occurrence of \(part.name)."
    a.addButton(withTitle: "Replace")
    a.addButton(withTitle: "Cancel")
    return a.runModal() == .alertFirstButtonReturn
  }
  func replace(_ range: ClosedRange<Int>, _ notes: [MusicCell], warn: Bool = false) {
    let old = part.cells.filter { $0.channel == channel && range.contains($0.row) }
    if warn && !confirm(old.count) { return }
    edit("Edit " + part.name) { song in
      song.patterns[pattern].cells.removeAll { $0.channel == channel && range.contains($0.row) }
      song.patterns[pattern].cells.append(contentsOf: notes)
    }
  }
  func add(_ r: Int, _ pitch: Int, through: Int? = nil) {
    guard let v = voice else { return }
    var cells = [MusicCell(row: r, channel: channel, pitch: pitch, instrument: v.id)]
    if let through, through < 63,
      !part.cells.contains(where: { $0.channel == channel && $0.row == through + 1 })
    {
      cells.append(MusicCell(row: through + 1, channel: channel, pitch: -1, instrument: v.id))
    }
    replace(r...max(through ?? r, cells.last?.row ?? r), cells, warn: true)
    move(tracker ? min(r + 1, 63) : r, channel)
  }
  func transpose(_ delta: Int) {
    var notes = part.cells.filter { $0.channel == channel && selection.contains($0.row) }
    for i in notes.indices where notes[i].pitch >= 0 {
      let index = Pitch.note(notes[i].pitch, channel) + delta
      notes[i].pitch = Pitch.period(max(0, min(127, index)), channel)
    }
    replace(selection, notes)
  }
  func copy() {
    clip = part.cells.filter { $0.channel == channel && selection.contains($0.row) }.map { cell in
      var c = cell
      c.row -= selection.lowerBound
      return c
    }
    width = selection.count
  }
  func paste() {
    guard let voice, !clip.isEmpty, row + width <= 64 else {
      p.status = "Choose a range that fits the pattern."
      return
    }
    var notes = clip.map { cell in
      var c = cell
      c.row += row
      if c.channel != channel {
        c.channel = channel
        c.instrument = voice.id
      }
      return c
    }
    // Roll selections carry the note duration. A tracker paste copies
    // just the selected cells, including any explicit cuts.
    if !tracker, row + width < 64, let last = notes.max(by: { $0.row < $1.row }), last.pitch >= 0,
      !part.cells.contains(where: { $0.row == row + width && $0.channel == channel })
    {
      notes.append(
        MusicCell(row: row + width, channel: channel, pitch: -1, instrument: last.instrument))
    }
    replace(row...max(row + width - 1, notes.last?.row ?? row), notes, warn: true)
  }
  func key(_ k: KeyPress) -> KeyPress.Result {
    let ext = k.modifiers.contains(.shift)
    if k.modifiers.contains(.option), let key = k.characters.first, let n = key.wholeNumberValue,
      var c = part.cells.first(where: { $0.channel == channel && $0.row == row && $0.pitch >= 0 })
    {
      c.volume = n
      replace(row...row, [c])
      return .handled
    }
    if k.modifiers.contains(.command) {
      if k.characters == "c" {
        copy()
        return .handled
      }
      if k.characters == "v" {
        paste()
        return .handled
      }
      return .ignored
    }
    switch k.key {
    case .upArrow: move(max(0, end - 1), channel, extend: ext)
    case .downArrow: move(min(63, end + 1), channel, extend: ext)
    case .leftArrow: move(row, max(0, channel - 1))
    case .rightArrow: move(row, min(3, channel + 1))
    case .delete: replace(selection, [])
    default:
      let keys = Array("awsedftgyhujk")
      guard let char = k.characters.lowercased().first else { return .ignored }
      if let i = keys.firstIndex(of: char) {
        add(row, Pitch.period((octave + 1) * 12 + i, channel))
      } else if char == "-" {
        add(row, -1)
      } else if let n = char.wholeNumberValue, s.instruments.indices.contains(n - 1),
        s.instruments[n - 1].channel == channel
      {
        instrument = s.instruments[n - 1].id
      } else {
        return .ignored
      }
    }
    return .handled
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      transport
      arrangement
      Picker("Channel", selection: $channel) {
        ForEach(0..<4, id: \.self) { Text(Voice.names[$0]).tag($0) }
      }.pickerStyle(.segmented)
      HStack {
        Picker("View", selection: $tracker) {
          Text("Piano roll").tag(false)
          Text("Tracker").tag(true)
        }.pickerStyle(.segmented).labelsHidden().frame(maxWidth: 220)
        Button(mask & (1 << channel) == 0 ? "Unmute" : "Mute") {
          mute ^= 1 << channel
          solo = false
          output.stop()
        }
        Toggle("Solo", isOn: $solo).onChange(of: solo) { output.stop() }
        if !tracker { Toggle("Guides", isOn: $guides) }
      }
      Group { if tracker { table } else { roll } }
        .focusable().focused($editing).onKeyPress(action: key)
      Text(
        "A–K · notes     − · cut     1–9 · instrument     Shift + ↑ ↓ · range     ⌘C / ⌘V · copy and paste"
      ).font(.caption).foregroundStyle(.secondary)
      editBar
      instrumentPanel
    }
  }
  var transport: some View {
    VStack(alignment: .leading) {
      HStack {
        Button("Song", systemImage: "play.fill") {
          output.play(
            p, book: b, song: s.id, ticks: s.ticks, loop: loop, mask: mask,
            repeatAt: s.loopStart * 64 * s.tempo)
        }
        Button("Pattern") {
          output.play(
            p, book: b, song: s.id, from: position * 64 * s.tempo, ticks: 64 * s.tempo, loop: loop,
            mask: mask)
        }
        Button("Cursor") {
          output.play(
            p, book: b, song: s.id, from: offset, ticks: s.ticks - offset, loop: loop, mask: mask,
            repeatAt: s.loopStart * 64 * s.tempo)
        }
        Button(output.paused ? "Resume" : "Pause") { output.toggle() }.disabled(!output.active)
        Button("Stop") { output.stop() }
        Toggle("Loop", isOn: $loop)
      }.controlSize(.small)
      HStack {
        Stepper(
          "Tempo · \(s.tempo) ticks/row",
          value: Binding(get: { s.tempo }, set: { n in edit("Tempo") { $0.tempo = n } }),
          in: 1...255)
        Spacer()
        TimelineView(.periodic(from: .now, by: 0.1)) { _ in
          let tick = output.active ? output.tick : offset
          Text(
            String(
              format: "%.2f s  ·  %02d / %02d / %02d", Double(tick) / 64, tick / s.tempo / 64 + 1,
              tick / s.tempo % 64, tick % s.tempo)
          ).font(.caption.monospacedDigit()).accessibilityLabel("Time, order, row and tick")
        }
      }
    }
  }
  var arrangement: some View {
    VStack(alignment: .leading) {
      ScrollView(.horizontal) {
        HStack {
          ForEach(s.order.indices, id: \.self) { i in
            let name = s.patterns.first { $0.id == s.order[i] }?.name ?? ""
            Button((s.loopStart == i ? "↻ " : "") + "\(i+1) · " + name) {
              order = i
              move(0, channel)
            }.tint(i == position ? Color.accentColor : Color.secondary).buttonStyle(
              .borderedProminent)
          }
        }
      }
      HStack {
        Menu("Add") {
          Button("Blank pattern") { append(Pattern(name: "Pattern \(s.patterns.count+1)")) }
          Button("Copy pattern") {
            var copy = part
            copy.id = UUID().uuidString
            copy.name += " copy"
            append(copy)
          }
          ForEach(s.patterns) { pat in
            Button("Repeat " + pat.name) {
              edit("Repeat pattern") { $0.order.append(pat.id) }
              order = s.order.count
            }
          }
        }
        Button("←") { shift(-1) }.accessibilityLabel("Move earlier").disabled(position == 0)
        Button("→") { shift(1) }.accessibilityLabel("Move later").disabled(
          position == s.order.count - 1)
        Button("Remove") {
          edit("Remove order") { a in
            a.order.remove(at: position)
            if a.loopStart > position || a.loopStart == a.order.count { a.loopStart -= 1 }
          }
          order = max(0, position - 1)
        }.disabled(s.order.count < 2)
        Button("Loop here") { edit("Loop start") { $0.loopStart = position } }
        if s.order.filter({ $0 == part.id }).count > 1 {
          Button("Make unique") { makeUnique() }
        }
      }.controlSize(.small)
      if s.order.filter({ $0 == part.id }).count > 1 {
        Text("Editing a shared pattern · all repeats change together").font(.caption)
      }
    }
  }
  func makeUnique() {
    var copy = part
    copy.id = UUID().uuidString
    copy.name += " copy"
    edit("Make unique") {
      $0.patterns.append(copy)
      $0.order[position] = copy.id
    }
  }
  func append(_ pattern: Pattern) {
    edit("Add pattern") {
      $0.patterns.append(pattern)
      $0.order.append(pattern.id)
    }
    order = s.order.count
  }
  func shift(_ n: Int) {
    edit("Move pattern") { song in
      song.order.swapAt(position, position + n)
      if song.loopStart == position {
        song.loopStart = position + n
      } else if song.loopStart == position + n {
        song.loopStart = position
      }
    }
    order = position + n
  }
  var editBar: some View {
    VStack(alignment: .leading) {
      HStack {
        Stepper("Row \(row)", value: Binding(get: { row }, set: { move($0, channel) }), in: 0...63)
        Stepper("Through \(end)", value: $end, in: 0...63)
        Stepper("Octave \(octave)", value: $octave, in: 2...7)
      }
      HStack {
        Button("Note") { add(row, Pitch.period((octave + 1) * 12, channel)) }
        Button("Cut") { add(row, -1) }
        Button("Clear") { replace(selection, []) }
        Button("Copy") { copy() }
        Button("Paste") { paste() }.disabled(clip.isEmpty)
        Button("−1") { transpose(-1) }.disabled(channel == 3)
        Button("+1") { transpose(1) }.disabled(channel == 3)
      }.controlSize(.small)
      if let c = part.cells.first(where: { $0.channel == channel && $0.row == row }), c.pitch >= 0 {
        HStack {
          Stepper(
            "Volume · \(c.volume.map(String.init) ?? "instrument")",
            value: Binding(
              get: { c.volume ?? voice?.volume ?? 10 },
              set: { n in
                var updated = c
                updated.volume = n
                replace(row...row, [updated])
              }), in: 0...15)
          Button("Reset") {
            var updated = c
            updated.volume = nil
            replace(row...row, [updated])
          }
          Button("Use instrument") {
            var updated = c
            updated.instrument = voice?.id ?? c.instrument
            replace(row...row, [updated])
          }
        }.controlSize(.small)
      }
    }
  }
  var table: some View {
    ScrollViewReader { proxy in
      ScrollView([.vertical, .horizontal]) {
        VStack(spacing: 1) {
          ForEach(0..<64, id: \.self) { i in
            HStack(spacing: 2) {
              Text(String(format: "%02d", i)).foregroundStyle(.secondary).frame(width: 25)
              ForEach(0..<4, id: \.self) { ch in
                Button(cellText(i, ch)) {
                  move(i, ch, extend: NSEvent.modifierFlags.contains(.shift))
                }
                .frame(width: 93, height: 20).buttonStyle(.plain)
                .background(
                  channel == ch && selection.contains(i)
                    ? Color.accentColor.opacity(0.32)
                    : Color.secondary.opacity(i % 4 == 0 ? 0.15 : 0.05)
                )
                .accessibilityLabel("Row \(i) \(Voice.names[ch]) \(cellText(i,ch))")
              }
            }.id(i)
          }
        }.font(.system(.caption, design: .monospaced))
      }.frame(height: 275).onChange(of: row) { proxy.scrollTo(row) }.onAppear {
        proxy.scrollTo(row)
      }
    }
  }
  func cellText(_ r: Int, _ c: Int) -> String {
    guard let n = part.cells.first(where: { $0.channel == c && $0.row == r }) else {
      return "·· ·· ··"
    }
    if n.pitch < 0 { return "CUT" }
    let id = (s.instruments.firstIndex { $0.id == n.instrument } ?? 0) + 1
    return (c == 3 ? "DR" : Pitch.label(Pitch.note(n.pitch, c))) + String(format: " %02d ", id)
      + (n.volume.map { "V\($0)" } ?? "··")
  }
  func length(_ cell: MusicCell) -> Int {
    let next =
      part.cells.filter { $0.channel == cell.channel && $0.row > cell.row }.map(\.row).min() ?? 64
    return next - cell.row
  }
  func rollGesture(_ g: DragGesture.Value, highest: Int, lanes: Int, finish: Bool) {
    let start = max(0, min(63, Int(g.startLocation.x / 16)))
    let stop = max(0, min(63, Int(g.location.x / 16)))
    let line = max(0, min(lanes - 1, Int(g.location.y / 14)))
    let sourceLine = Int(g.startLocation.y / 14)
    let original = part.cells.first { cell in
      cell.channel == channel && cell.pitch >= 0 && cell.row <= start
        && start < cell.row + length(cell)
        && (channel == 3 || highest - Pitch.note(cell.pitch, channel) == sourceLine)
    }
    defer { if finish { drag = nil } }
    guard let note = original else {
      drag = (start, max(start, stop), line)
      if finish { add(start, Pitch.period(highest - line, channel), through: max(start, stop)) }
      return
    }
    let old = note.row
    let size = length(note)
    let after = old + size
    let resize = g.startLocation.x >= CGFloat(after * 16 - 6)
    let first = resize ? old : max(0, min(64 - size, old + stop - start))
    let last = resize ? max(first, stop) : first + size - 1
    drag = (first, last, resize ? sourceLine : line)
    guard finish else { return }
    if abs(g.translation.width) < 3 && abs(g.translation.height) < 3 {
      move(old, channel)
      end = after - 1
      return
    }
    moveNote(
      note, first: first, last: last,
      pitch: !resize && channel != 3 && sourceLine != line
        ? Pitch.period(highest - line, channel) : note.pitch,
      copying: NSEvent.modifierFlags.contains(.option))
  }
  func moveNote(_ original: MusicCell, first: Int, last: Int, pitch: Int, copying: Bool = false) {
    guard first >= 0, last < 64, first <= last else { return }
    var note = original
    let old = note.row
    let after = note.row + length(note)
    let resize = old == first
    note.row = first
    note.pitch = pitch
    var cells = part.cells
    if !copying {
      cells.removeAll {
        $0.channel == channel && ($0.row == old || ($0.row == after && $0.pitch < 0))
      }
    }
    // If another note ended at this onset, retain that boundary when
    // moving it. Otherwise the previous note would grow into the gap.
    if !copying && first > old {
      cells.append(MusicCell(row: old, channel: channel, pitch: -1, instrument: note.instrument))
    }
    let conflicts = cells.filter {
      $0.channel == channel && (first...last).contains($0.row) && $0.pitch >= 0
    }
    guard confirm(conflicts.count) else { return }
    cells.removeAll { $0.channel == channel && (first...last).contains($0.row) }
    cells.append(note)
    if last < 63 && !cells.contains(where: { $0.channel == channel && $0.row == last + 1 }) {
      cells.append(
        MusicCell(row: last + 1, channel: channel, pitch: -1, instrument: note.instrument))
    }
    edit(copying ? "Copy note" : resize ? "Resize note" : "Move note") {
      $0.patterns[pattern].cells = cells
    }
    move(first, channel)
    end = last
  }
  @ViewBuilder var accessibleRoll: some View {
    ForEach(
      part.cells.filter { $0.channel == channel && $0.pitch >= 0 }.sorted { $0.row < $1.row },
      id: \.row
    ) { n in
      let last = n.row + length(n) - 1
      Button(
        "\(Voice.names[channel]), \(cellText(n.row, channel)), row \(n.row), \(length(n)) rows"
      ) {
        move(n.row, channel)
        end = last
      }
      .accessibilityAddTraits(row == n.row ? .isSelected : [])
      .accessibilityAction(named: "Move earlier") {
        moveNote(n, first: n.row - 1, last: last - 1, pitch: n.pitch)
      }
      .accessibilityAction(named: "Move later") {
        moveNote(n, first: n.row + 1, last: last + 1, pitch: n.pitch)
      }
      .accessibilityAction(named: "Shorten") {
        moveNote(n, first: n.row, last: last - 1, pitch: n.pitch)
      }
      .accessibilityAction(named: "Lengthen") {
        moveNote(n, first: n.row, last: last + 1, pitch: n.pitch)
      }
    }
  }
  var roll: some View {
    let lanes = channel == 3 ? 1 : 24
    let highest = (octave + 1) * 12 + lanes - 1
    return HStack(spacing: 0) {
      VStack(spacing: 0) {
        Text("Row").font(.caption2).foregroundStyle(.secondary).frame(height: 18)
        ForEach(0..<lanes, id: \.self) { i in
          Text(channel == 3 ? "Hit" : Pitch.label(highest - i)).font(.caption2).frame(
            width: 35, height: 14)
        }
      }
      ScrollView(.horizontal) {
        VStack(spacing: 0) {
          HStack(spacing: 0) {
            ForEach(0..<16, id: \.self) { i in
              Text(String(format: "%02d", i * 4)).font(.caption2.monospacedDigit())
                .foregroundStyle(.secondary).frame(width: 64, height: 18, alignment: .leading)
            }
          }
          Canvas { ctx, _ in
            for i in 0..<lanes {
              if [1, 3, 6, 8, 10].contains((highest - i) % 12) {
                ctx.fill(
                  Path(CGRect(x: 0, y: i * 14, width: 1024, height: 13)),
                  with: .color(.secondary.opacity(0.08)))
              }
            }
            for i in 0..<64 {
              let r = CGRect(x: i * 16, y: 0, width: 15, height: lanes * 14)
              ctx.fill(
                Path(r),
                with: .color(
                  selection.contains(i)
                    ? .accentColor.opacity(0.23) : .secondary.opacity(i % 4 == 0 ? 0.14 : 0.055)))
            }
            for n in part.cells
            where n.pitch >= 0 && (channel == n.channel || guides && channel != 3 && n.channel != 3)
            {
              let line = channel == 3 ? 0 : highest - Pitch.note(n.pitch, n.channel)
              if line < 0 || line >= lanes { continue }
              let next = n.row + length(n)
              let r = CGRect(
                x: n.row * 16, y: line * 14, width: (next - n.row) * 16 - 1, height: 13)
              ctx.fill(
                Path(roundedRect: r, cornerRadius: 3),
                with: .color(n.channel == channel ? .accentColor : .secondary.opacity(0.25)))
            }
            if let (a, z, l) = drag {
              ctx.fill(
                Path(CGRect(x: a * 16, y: l * 14, width: (z - a + 1) * 16, height: 13)),
                with: .color(.orange))
            }
          }.frame(width: 1024, height: CGFloat(lanes * 14))
            .gesture(
              DragGesture(minimumDistance: 0)
                .onChanged { rollGesture($0, highest: highest, lanes: lanes, finish: false) }
                .onEnded { rollGesture($0, highest: highest, lanes: lanes, finish: true) }
            )
            .help("Drag to draw or move. Drag a note’s right edge to resize. Option-drag to copy.")
            .accessibilityChildren { accessibleRoll }
            .accessibilityHint("Switch to Tracker to edit individual cells.")
            .accessibilityLabel("Piano roll · \(Voice.names[channel]) · row \(row)")
        }
      }
    }
  }
  @ViewBuilder var instrumentPanel: some View {
    Divider()
    HStack {
      Picker("Instrument", selection: Binding(get: { voice?.id ?? "" }, set: { instrument = $0 })) {
        ForEach(s.instruments.indices, id: \.self) { i in
          if s.instruments[i].channel == channel {
            Text("\(i+1) · " + s.instruments[i].name).tag(s.instruments[i].id)
          }
        }
      }
      Button("New") { newVoice(Voice(name: Voice.names[channel], channel: channel)) }
      if let v = voice {
        Button("Duplicate") {
          var copy = v
          copy.id = UUID().uuidString
          copy.name += " copy"
          newVoice(copy)
        }
      }
    }
    if let v = voice, let i = s.instruments.firstIndex(where: { $0.id == v.id }) {
      HStack {
        Button("Rename") {
          if let name = p.nameDialog("Instrument name", v.name) {
            edit("Rename instrument") { $0.instruments[i].name = name }
          }
        }
        Button("Audition") {
          var book = b
          let effect = SoundAsset(name: "Test", steps: [SoundStep(ticks: 24, voice: v)])
          book.sounds.append(effect)
          output.play(p, book: book, sound: effect.id, ticks: 24)
        }
        Text(
          s.patterns.filter { $0.cells.contains { $0.instrument == v.id } }.map(\.name).joined(
            separator: ", ")
        ).font(.caption)
      }
      VoiceControls(voice: v) { next in edit("Edit instrument") { $0.instruments[i] = next } }
    }
  }
  func newVoice(_ v: Voice) {
    edit("Add instrument") { $0.instruments.append(v) }
    instrument = v.id
  }
}
