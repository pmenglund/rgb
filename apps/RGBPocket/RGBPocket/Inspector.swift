// SPDX-License-Identifier: MIT
import AppKit
import SwiftUI

extension Game {
  func inspect(_ frame: UInt64) throws -> Capture {
    var rgb = [UInt8](repeating: 0, count: Int(RP_RGB_BYTES))
    var bytes = [UInt8](repeating: 0, count: 65536)
    var count = 0
    guard rp_observe(id, frame, &rgb, Int(RP_RGB_BYTES), &bytes, 65536, &count) == 0 else {
      throw StudioError(
        "This frame is no longer available. Pause again or choose a retained frame.")
    }
    let state = try JSONDecoder().decode(Observation.self, from: Data(bytes.prefix(count)))
    try ensureStudio(state.frame == frame)
    return Capture(state: state, rgb: Data(rgb))
  }
}

@MainActor final class PocketInspector: ObservableObject {
  @Published var capture: Capture?
  @Published var map: BuildMap?
  @Published private(set) var selected = ""
  private static let choiceHint = "Choose an object to inspect."
  @Published var region = CGRect(x: 0, y: 0, width: 160, height: 144)
  @Published var notice = "" {
    didSet { if !notice.isEmpty { AccessibilityNotification.Announcement(notice).post() } }
  }
  @Published var history: [Observation] = []
  @Published var watchedBit = 0
  @Published var busy = false
  @Published var options = [PickTarget]()
  private var window: NSWindow?
  private weak var source: Game?
  private var authorized: URL?
  private(set) var latest: UInt64 = 0
  private var generation = UUID()
  var item: PickTarget? { options.first { $0.id == selected } }
  var canCycle: Bool {
    window?.isVisible == true && window?.attachedSheet == nil && capture != nil
      && !busy && !options.isEmpty
  }
  func select(_ id: String) {
    guard let capture, !busy else { return }
    let target = options.first { $0.id == id }
    guard id.isEmpty || target != nil else { return }
    selected = id
    if notice == Self.choiceHint { notice = "" }
    if let target {
      AccessibilityNotification.Announcement(target.summary(capture.state)).post()
    }
  }
  func cycle(backward: Bool) {
    guard !options.isEmpty else { return }
    let index: Int
    if let current = options.firstIndex(where: { $0.id == selected }) {
      index = (current + (backward ? options.count - 1 : 1)) % options.count
    } else {
      index = backward ? options.count - 1 : 0
    }
    select(options[index].id)
  }
  var outline: CGRect? {
    guard let frame = capture else { return nil }
    return item?.bounds(frame.state) ?? region
  }
  func isCurrent(_ game: Game?, _ frame: UInt64) -> Bool {
    source === game && frame == capture?.state.frame && window?.isVisible == true
  }
  func open(_ player: Player, point: CGPoint? = nil) {
    guard !player.running, let game = player.inspectedGame, player.frame > 0 else { return }
    if game !== source { authorized = nil }
    source = game
    capture = nil
    options = []
    map = nil
    latest = player.frame
    if window == nil {
      let panel = NSPanel(
        contentRect: NSRect(x: 0, y: 0, width: 412, height: 710),
        styleMask: [.titled, .closable, .resizable, .utilityWindow], backing: .buffered,
        defer: false)
      panel.title = "Inspect in RGB Pocket"
      panel.isReleasedWhenClosed = false
      panel.contentView = NSHostingView(rootView: InspectorView(model: self))
      panel.center()
      window = panel
    }
    window?.makeKeyAndOrderFront(nil)
    load(latest, point: point)
  }
  func load(_ n: UInt64, point: CGPoint? = nil) {
    guard let game = source, n > 0, n <= latest else {
      notice = "Outside the retained frames."
      return
    }
    let ticket = UUID()
    generation = ticket
    busy = true
    let origin = capture?.state
    let folder = authorized ?? game.studioBuild
    Game.owner.async { [weak self] in
      let outcome = Result {
        let frame = try game.inspect(n)
        try ensureStudio(
          origin?.sameRun(as: frame.state) ?? true, "The game restarted. Pause and inspect again.")
        return frame
      }
      DispatchQueue.global(qos: .userInitiated).async { [weak self] in
        let result = outcome.map { frame -> (Capture, BuildMap?) in
          let base = FileManager.default.urls(
            for: .applicationSupportDirectory, in: .userDomainMask)[0]
          let root = folder ?? base.appendingPathComponent("RGB Studio/Builds/" + frame.state.rom)
          return (frame, try? BuildMap(authorized: root, for: frame.state))
        }
        DispatchQueue.main.async { [weak self] in
          guard let self, generation == ticket else { return }
          busy = false
          history = []
          switch result {
          case .success(let (frame, mapping)):
            capture = frame
            map = mapping
            pick(point)
          case .failure(let error):
            capture = nil
            map = nil
            options = []
            notice = error.localizedDescription
          }
        }
      }
    }
  }
  func pick(_ point: CGPoint?) {
    guard let capture, !busy else { return }
    region =
      point.map { CGRect(x: Int($0.x) / 8 * 8, y: Int($0.y) / 8 * 8, width: 8, height: 8) }
      ?? CGRect(x: 0, y: 0, width: 160, height: 144)
    options = (map?.targets ?? []).filter { target in
      point.map { target.bounds(capture.state)?.contains($0) == true } ?? true
    }
    select(options.count == 1 ? options[0].id : "")
    notice =
      options.isEmpty
      ? "Region only. No verified object at this location."
      : options.count > 1 ? Self.choiceHint : ""
  }
  func authorize() {
    guard let frame = capture else { return }
    let panel = NSOpenPanel()
    panel.canChooseDirectories = true
    panel.canChooseFiles = false
    panel.message = "Choose a trusted build folder containing the receipt and source snapshot."
    if panel.runModal() == .OK, let url = panel.url {
      do {
        map = try BuildMap(authorized: url, for: frame.state)
        authorized = url
        pick(nil)
      } catch { notice = error.localizedDescription }
    }
  }
  func trace() {
    guard let game = source, let s = capture?.state else { return }
    let ticket = generation
    Game.owner.async { [weak self] in
      var frames = [Observation]()
      for n in stride(from: s.frame, through: max(s.first, s.frame > 15 ? s.frame - 15 : 1), by: -1)
      {
        guard let f = try? game.inspect(n).state, s.sameRun(as: f) else { break }
        frames.append(f)
      }
      let result = Array(frames.reversed())
      DispatchQueue.main.async { [weak self] in
        guard let self, generation == ticket else { return }
        history = result
        if result.last?.frame != s.frame { notice = "Some history is unavailable." }
      }
    }
  }
  func link(_ frame: Capture, _ target: PickTarget, _ map: BuildMap, symbol: String? = nil) -> () ->
    Void
  {
    let packet = Handoff(
      nonce: UUID(), created: Date(), capture: frame, selection: target.id,
      revision: map.receipt.revision, symbol: symbol, liveID: map.liveID)
    return { [weak self] in
      Task {
        do {
          let fresh = Handoff(
            nonce: UUID(), created: Date(), capture: packet.capture, selection: packet.selection,
            revision: packet.revision, symbol: packet.symbol, liveID: packet.liveID)
          try await fresh.open()
        } catch { self?.notice = error.localizedDescription }
      }
    }
  }
  func step(_ delta: Int) {
    if let s = capture?.state { load(UInt64(max(1, Int(s.frame) + delta))) }
  }
}

struct PocketOutline: View {
  @ObservedObject var model: PocketInspector
  let game: Game?
  let frame: UInt64
  var body: some View {
    GeometryReader { proxy in
      if model.isCurrent(game, frame), let rect = model.outline {
        let u = proxy.size.width / 160
        Rectangle().strokeBorder(.orange, lineWidth: 2).frame(
          width: rect.width * u, height: rect.height * u
        )
        .offset(x: rect.minX * u, y: rect.minY * u)
      }
    }.allowsHitTesting(false)
  }
}

struct InspectorView: View {
  @ObservedObject var model: PocketInspector
  @State private var review: Evidence?
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 12) {
        if let frame = model.capture, let image = frame.image {
          HStack {
            Button("Previous", systemImage: "chevron.left") { model.step(-1) }.keyboardShortcut(
              .leftArrow, modifiers: [.command]
            ).disabled(model.busy || frame.state.frame <= frame.state.first)
            Spacer()
            Text("Frame " + String(frame.state.frame)).font(.headline.monospacedDigit())
            Spacer()
            Button("Next", systemImage: "chevron.right") { model.step(1) }.keyboardShortcut(
              .rightArrow, modifiers: [.command]
            ).disabled(model.busy || frame.state.frame >= model.latest)
          }
          Text("Retained frames \(frame.state.first)–\(model.latest)").font(.caption)
          Image(decorative: image, scale: 1).interpolation(.none).resizable().frame(
            width: 320, height: 288
          )
          .overlay(alignment: .topLeading) {
            if let r = model.outline {
              Rectangle().strokeBorder(.orange, lineWidth: 2)
                .frame(width: r.width * 2, height: r.height * 2).offset(
                  x: r.minX * 2, y: r.minY * 2)
            }
          }
          .accessibilityLabel("Paused picture. Select an object in the Inspect menu.")
          .onTapGesture { p in model.pick(Capture.pixel(p, in: CGSize(width: 320, height: 288))) }
          .frame(maxWidth: .infinity)
          Text("Cycle \(frame.state.cycle)  ·  \(frame.state.rom.prefix(10))").font(
            .caption.monospaced()
          ).foregroundStyle(.secondary)
          Picker("Inspect", selection: Binding(get: { model.selected }, set: model.select)) {
            Text("Image region").tag("")
            ForEach(model.options) { target in
              if let r = target.bounds(frame.state) {
                Text("\(target.name) · \(target.layer) (\(Int(r.minX)), \(Int(r.minY)))").tag(
                  target.id)
              }
            }
          }.disabled(model.busy)
          if let tick = frame.state.field("game.audio_tick")?.value {
            let state = frame.state
            let event = state.field("game.audio_event")?.value ?? 0
            let source = state.field("game.audio_source")?.value ?? 0
            let requests = state.field("game.audio_requests")?.value ?? 0
            let winner = state.field("game.audio_effect")?.value ?? 0
            let count = requests.nonzeroBitCount - (winner == 0 ? 0 : 1)
            let branch =
              event < 2
              ? "Entry" : "Slot \((event-2)/2) · " + (event % 2 == 0 ? "Success or hit" : "Locked")
            VStack(alignment: .leading) {
              Text("Last audio event · tick \(tick)").bold()
              Text("Room index \(source) · " + branch)
              Text(
                "Track \(state.field("game.audio_track")?.value ?? 0) · Effect \(winner) · \(count) suppressed"
              )
              Text("Open in Studio to see the matching assets and sources.")
            }.font(.caption).frame(maxWidth: .infinity, alignment: .leading)
          }
          if let target = model.item {
            Text(target.summary(frame.state)).font(.headline).textSelection(.enabled)
            ForEach(target.links, id: \.self) { link in
              DisclosureGroup(link.symbol) {
                if let map = model.map {
                  Button(
                    "Open Source in RGB Studio",
                    action: model.link(frame, target, map, symbol: link.symbol))
                }
                Text((try? model.map?.excerpt(link)) ?? "Rebuild to refresh this source.")
                  .font(.caption.monospaced()).textSelection(.enabled)
              }
            }
            if let map = model.map {
              Button("Open in RGB Studio", action: model.link(frame, target, map))
            }
            Button("Trace last 16 frames") { model.trace() }
            if frame.state.field("game.power") != nil {
              Picker("Watch lamp", selection: $model.watchedBit) {
                ForEach(0..<8, id: \.self) { bit in Text("Lamp \(bit+1)").tag(bit) }
              }
              if !model.history.isEmpty {
                Text(
                  PickTarget.watch(model.watchedBit, states: model.history, endingAt: frame.state)
                    .joined(separator: "\n")
                ).font(.caption.monospaced())
              }
            }
            if !model.history.isEmpty {
              let rows = target.trace(model.history, endingAt: frame.state)
              Text(rows.joined(separator: "\n")).font(.caption.monospaced())
              if rows.count != model.history.count {
                Text("Trace stopped at a gap or instance change.")
              }
            }
          }
          Button("Ask Codex…") {
            do {
              var evidence = try Evidence.paused(
                frame, target: model.item, map: model.map,
                region: model.outline ?? model.region, history: model.history)
              if let t = model.item, let map = model.map {
                for link in t.links {
                  evidence.follow[link.symbol] = model.link(frame, t, map, symbol: link.symbol)
                }
              }
              review = evidence
            } catch { model.notice = error.localizedDescription }
          }.buttonStyle(.borderedProminent).disabled(model.busy)
          Button("Choose Trusted Build…") { model.authorize() }
        }
        if model.busy { ProgressView() }
        if !model.notice.isEmpty { Text(model.notice).foregroundStyle(.secondary) }
      }.padding(18)
    }.frame(minWidth: 365, minHeight: 425).sheet(item: $review) { AskView(evidence: $0) }
  }
}
