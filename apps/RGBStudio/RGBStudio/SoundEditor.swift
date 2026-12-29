// SPDX-License-Identifier: MIT
import SwiftUI

struct AudioWorkspace: View {
  @ObservedObject var p: Project
  let entry: LibraryEntry
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 14) {
        Label(entry.name, systemImage: entry.icon).font(.title.bold())
        if let b = p.audio {
          if let i = b.sounds.firstIndex(where: { $0.id == entry.key }) {
            SoundEditor(p: p, b: b, s: b.sounds[i], output: p.audition)
          } else if let i = b.songs.firstIndex(where: { $0.id == entry.key }) {
            MusicEditor(p: p, b: b, s: b.songs[i], output: p.audition)
          }
        }
      }.padding().frame(maxWidth: 850, alignment: .leading)
    }.onDisappear { p.audition.stop() }
      .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignMainNotification)) {
        _ in p.audition.stop()
      }
  }
}

struct VoiceControls: View {
  let voice: Voice
  var allowChannel = false
  let change: (Voice) -> Void
  func number(_ key: WritableKeyPath<Voice, Int>) -> Binding<Int> {
    Binding(
      get: { voice[keyPath: key] },
      set: {
        var v = voice
        v[keyPath: key] = $0
        change(v)
      })
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      if allowChannel {
        Picker("Channel", selection: number(\.channel)) {
          ForEach(0..<4, id: \.self) { Text(Voice.names[$0]).tag($0) }
        }.pickerStyle(.segmented)
      }
      if voice.channel < 2 {
        Picker("Duty", selection: number(\.duty)) {
          ForEach(0..<4, id: \.self) { Text(["12.5%", "25%", "50%", "75%"][$0]).tag($0) }
        }.pickerStyle(.segmented)
        if voice.channel == 0 {
          Stepper("Sweep register · \(voice.sweep)", value: number(\.sweep), in: 0...127)
            .help("Bits 4–6 set pace, bit 3 subtracts and bits 0–2 set shift.")
        }
      }
      if voice.channel == 2 {
        WaveGrid(voice: voice, change: change)
        Picker(
          "Output",
          selection: Binding(
            get: { voice.volume == 0 ? 0 : voice.volume <= 4 ? 4 : voice.volume <= 8 ? 8 : 15 },
            set: { number(\.volume).wrappedValue = $0 })
        ) {
          Text("Off").tag(0)
          Text("25%").tag(4)
          Text("50%").tag(8)
          Text("100%").tag(15)
        }.pickerStyle(.segmented)
      } else {
        if voice.channel == 3 {
          Stepper(
            "Clock shift · \(voice.noise>>4)",
            value: Binding(
              get: { voice.noise >> 4 },
              set: { number(\.noise).wrappedValue = ($0 << 4) | (voice.noise & 15) }), in: 0...15)
          Stepper(
            "Divisor · \(voice.noise&7)",
            value: Binding(
              get: { voice.noise & 7 },
              set: { number(\.noise).wrappedValue = (voice.noise & 248) | $0 }), in: 0...7)
          Toggle(
            "Short noise (7-bit)",
            isOn: Binding(
              get: { voice.noise & 8 != 0 },
              set: { number(\.noise).wrappedValue = (voice.noise & 247) | ($0 ? 8 : 0) }))
        }
        HStack {
          Stepper("Volume · \(voice.volume)", value: number(\.volume), in: 0...15)
          Stepper(
            "Envelope · \(voice.decay&7)",
            value: Binding(
              get: { voice.decay & 7 },
              set: { number(\.decay).wrappedValue = (voice.decay & 8) | $0 }), in: 0...7)
          Toggle(
            "Rise",
            isOn: Binding(
              get: { voice.decay >= 8 },
              set: { number(\.decay).wrappedValue = (voice.decay & 7) | ($0 ? 8 : 0) }))
        }
      }
    }
  }
}
struct WaveGrid: View {
  let voice: Voice
  let change: (Voice) -> Void
  @State private var draft: [Int]?
  @State private var index = 0
  var body: some View {
    GeometryReader { g in
      let w = g.size.width / 32
      Canvas { ctx, size in
        for (i, v) in (draft ?? voice.wave).enumerated() {
          let h = size.height * CGFloat(v + 1) / 16
          ctx.fill(
            Path(CGRect(x: CGFloat(i) * w, y: size.height - h, width: w - 1, height: h)),
            with: .color(i == index ? .orange : .accentColor))
        }
      }.background(.quaternary).gesture(
        DragGesture(minimumDistance: 0).onChanged { value in
          var wave = draft ?? voice.wave
          index = max(0, min(31, Int(value.location.x / max(w, 1))))
          wave[index] = min(15, max(0, 15 - Int(value.location.y * 16 / g.size.height)))
          draft = wave
        }.onEnded { _ in
          if let draft {
            var v = voice
            v.wave = draft
            change(v)
          }
          draft = nil
        })
    }.frame(height: 96)
    HStack {
      Stepper("Sample \(index+1)", value: $index, in: 0...31)
      Stepper(
        "Level \(voice.wave[index])",
        value: Binding(
          get: { voice.wave[index] },
          set: {
            var v = voice
            v.wave[index] = $0
            change(v)
          }), in: 0...15)
    }
  }
}

struct SoundEditor: View {
  @ObservedObject var p: Project
  let b: AudioBook
  let s: SoundAsset
  @ObservedObject var output: Audition
  @State private var cursor = 0
  @State private var last = 0
  @State private var dragTicks: Int?
  @State private var loop = false
  @State private var roomID = -1
  var selected: Int { min(cursor, max(0, s.steps.count - 1)) }
  func edit(_ title: String, _ f: (inout SoundAsset) -> Void) {
    var book = b
    guard let i = book.sounds.firstIndex(where: { $0.id == s.id }) else { return }
    f(&book.sounds[i])
    output.stop()
    p.handle { try p.audioEdit(title, book) }
  }
  func step(_ update: (inout SoundStep) -> Void) {
    edit("Edit step") { update(&$0.steps[selected]) }
  }
  func describe(_ st: SoundStep) -> String {
    if st.pitch < 0 { return st.pitch == -2 ? "Rest" : "Cut" }
    let ch = st.voice.channel
    return Voice.names[ch] + (ch == 3 ? "" : " · " + Pitch.label(Pitch.note(st.pitch, ch)))
  }
  func insert(_ pitch: Int) {
    let at = s.steps.isEmpty ? 0 : selected + 1
    var next = s.steps.isEmpty ? SoundStep() : s.steps[selected]
    next.pitch = pitch
    if pitch == -1 { next.ticks = 1 }
    edit("Insert step") { $0.steps.insert(next, at: at) }
    cursor = at
    last = at
  }
  func listen(_ range: Range<Int>) {
    var book = b
    guard let i = book.sounds.firstIndex(where: { $0.id == s.id }) else { return }
    book.sounds[i].steps = Array(s.steps[range])
    let song = b.link("room:\(roomID)", "enter").track ?? ""
    output.play(
      p, book: book, sound: s.id, song: song, ticks: book.sounds[i].ticks + (song.isEmpty ? 0 : 24),
      loop: loop)
  }
  var body: some View {
    HStack {
      Button("Play", systemImage: "play.fill") { listen(s.steps.indices) }.disabled(s.steps.isEmpty)
      Button("Stop", systemImage: "stop.fill") { output.stop() }.disabled(!output.active)
      Toggle("Loop", isOn: $loop)
      Spacer()
      Text(String(format: "%d ticks · %.1f ms", s.ticks, Double(s.ticks) * 1000 / 64))
        .monospacedDigit()
    }
    Picker("Listen in room", selection: $roomID) {
      Text("Sound alone").tag(-1)
      ForEach(p.world?.rooms ?? [], id: \.id) { r in Text(r.name ?? "Room").tag(r.id ?? 0) }
    }
    Picker(
      "Priority",
      selection: Binding(
        get: { s.priority }, set: { n in edit("Effect priority") { $0.priority = n } })
    ) {
      Text("Low").tag(0)
      Text("Normal").tag(1)
      Text("High").tag(2)
    }.pickerStyle(.segmented)
    ScrollView(.horizontal) {
      HStack(spacing: 3) {
        ForEach(s.steps.indices, id: \.self) { i in
          let st = s.steps[i]
          let length = (i == selected ? dragTicks : nil) ?? st.ticks
          VStack(alignment: .leading) {
            Text("\(s.steps.prefix(i).reduce(0){$0+$1.ticks})").font(.caption.monospacedDigit())
            HStack(spacing: 0) {
              Button {
                cursor = i
                last = i
              } label: {
                VStack(alignment: .leading) {
                  Text(describe(st)).font(.caption.bold())
                  Text("\(length) t").font(.caption)
                }.frame(width: max(82, CGFloat(length) * 8), height: 54)
              }.buttonStyle(.plain).accessibilityLabel(
                "Step \(i+1), \(describe(st)), \(length) ticks"
              )
              .accessibilityAddTraits(i == selected ? .isSelected : [])
              Capsule().fill(.secondary.opacity(0.7)).frame(width: 3, height: 22)
                .frame(width: 14, height: 55).contentShape(Rectangle())
                .help("Drag to change duration").accessibilityLabel("Resize step \(i+1)")
                .gesture(
                  DragGesture().onChanged { v in
                    cursor = i
                    last = i
                    dragTicks = min(255, max(1, st.ticks + Int(v.translation.width / 8)))
                  }
                  .onEnded { _ in
                    if let dragTicks { step { $0.ticks = dragTicks } }
                    dragTicks = nil
                  })
            }.background(
              i == selected ? Color.accentColor.opacity(0.28) : Color.secondary.opacity(0.12),
              in: RoundedRectangle(cornerRadius: 5))
          }
        }
      }
    }
    ViewThatFits(in: .horizontal) {
      HStack {
        insertions
        operations
      }
      VStack(alignment: .leading) {
        HStack { insertions }
        HStack { operations }
      }
    }
    if s.steps.isEmpty {
      ContentUnavailableView(
        "Start with a step", systemImage: "waveform",
        description: Text("Add a note, rest or cut to the sequence."))
    } else {
      let st = s.steps[selected]
      HStack {
        Stepper(
          "Step \(selected+1)",
          value: Binding(
            get: { selected },
            set: {
              cursor = $0
              last = $0
            }), in: s.steps.indices.lowerBound...s.steps.count - 1)
        Stepper(
          "Duration · \(st.ticks) ticks",
          value: Binding(get: { st.ticks }, set: { n in step { $0.ticks = n } }), in: 1...255)
      }
      if st.pitch >= 0 {
        if st.voice.channel != 3 {
          let channel = st.voice.channel
          let note = Pitch.note(st.pitch, channel)
          HStack {
            Stepper(
              "Note · \(Pitch.label(note))",
              value: Binding(
                get: { note }, set: { n in step { $0.pitch = Pitch.period(n, channel) } }),
              in: Pitch.note(0, channel)...127
            )
            .help("Change pitch by one semitone")
            Text(
              String(
                format: "%.1f Hz", (channel == 2 ? 65536.0 : 131072.0) / Double(2048 - st.pitch)))
            Spacer()
            Stepper(
              "Octave · \(note / 12 - 1)",
              onIncrement: {
                step { $0.pitch = Pitch.period(min(127, note + 12), channel) }
              },
              onDecrement: {
                step { $0.pitch = Pitch.period(max(Pitch.note(0, channel), note - 12), channel) }
              })
          }
          DisclosureGroup("Fine tuning") {
            HStack {
              Stepper(
                "Period · \(st.pitch)",
                value: Binding(get: { st.pitch }, set: { n in step { $0.pitch = n } }), in: 0...2047
              )
              TextField(
                "Period",
                value: Binding(
                  get: { st.pitch }, set: { n in step { $0.pitch = max(0, min(2047, n)) } }),
                format: .number.grouping(.never)
              ).frame(width: 64)
            }
          }
        }
        VoiceControls(voice: st.voice, allowChannel: true) { v in step { $0.voice = v } }
      }
      HStack {
        Button("Audition step") { listen(selected..<selected + 1) }
        Button("From cursor") { listen(selected..<s.steps.count) }
        Stepper(
          "Through \(min(s.steps.count,max(last,selected)+1))", value: $last,
          in: selected...s.steps.count - 1)
        Button("Selection") { listen(selected..<min(s.steps.count, max(last, selected) + 1)) }
      }
    }
  }
  @ViewBuilder var insertions: some View {
    Button("+ Note") {
      insert(s.steps.isEmpty || s.steps[selected].pitch < 0 ? 1750 : s.steps[selected].pitch)
    }
    Button("Rest") { insert(-2) }
    Button("Cut") { insert(-1) }
  }
  @ViewBuilder var operations: some View {
    if !s.steps.isEmpty {
      Button("Earlier") {
        edit("Move step") { $0.steps.swapAt(selected, selected - 1) }
        cursor = selected - 1
      }.disabled(selected == 0)
      Button("Later") {
        edit("Move step") { $0.steps.swapAt(selected, selected + 1) }
        cursor = selected + 1
      }.disabled(selected + 1 >= s.steps.count)
      Button("Copy") {
        edit("Duplicate step") { $0.steps.insert(s.steps[selected], at: selected + 1) }
      }
      Button("Split") {
        edit("Split step") { a in
          var tail = a.steps[selected]
          tail.ticks /= 2
          a.steps[selected].ticks -= tail.ticks
          a.steps.insert(tail, at: selected + 1)
        }
      }.disabled(s.steps[selected].ticks < 2)
      Button("Delete") { edit("Delete step") { $0.steps.remove(at: selected) } }
    }
  }
}
