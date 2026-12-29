// SPDX-License-Identifier: MIT
import SwiftUI

struct CartridgeReport: Decodable {
  struct Slot: Decodable, Identifiable {
    let slot, x, y, tile: Int
    var id: Int { slot }
  }
  struct Peak: Decodable {
    let scanline, frame, height: Int
    let contributors: [Slot]
  }
  struct Sample: Decodable {
    private enum CodingKeys: String, CodingKey {
      case peak, sprites, line, longest, normal, stretched
      case sampledMinSP = "sampled_min_sp"
      case backgroundIndices = "background_indices"
    }
    let peak: Peak?
    let sprites, line, longest, normal, stretched, sampledMinSP, backgroundIndices: Int?
  }
  struct Bank: Decodable { let index, used: Int }
  private enum CodingKeys: String, CodingKey {
    case banks, mode, route, scenario, frames, missed, cartridge, sram, rom, sample
    case studioVersion = "studio_version"
    case romSHA256 = "rom_sha256"
    case firstFrame = "first_frame"
    case staticWRAM = "static_wram"
  }
  let banks: [Bank]?
  let studioVersion: Int?
  let romSHA256, mode, route, scenario: String?
  let frames, firstFrame, missed, cartridge, sram, staticWRAM, rom: Int?
  let sample: Sample?
  static func read(_ data: Data?) -> Self? {
    guard let data else { return nil }
    guard let r = try? JSONDecoder().decode(Self.self, from: data),
      r.studioVersion == 1, let hash = r.romSHA256, PrivateFiles.validDigest(hash),
      let route = r.route, let n = r.frames, (1...10_000_000).contains(n),
      let start = r.firstFrame, start > 0,
      (r.mode == "inspection" && PrivateFiles.validDigest(route))
        || (r.mode == "preview" && route == "idle"),
      [
        r.rom, r.staticWRAM, r.sram, r.cartridge, r.missed, r.sample?.longest, r.sample?.normal,
        r.sample?.stretched,
      ].compactMap({ $0 }).allSatisfy({ $0 >= 0 }),
      (0...40).contains(r.sample?.line ?? 0), (0...40).contains(r.sample?.sprites ?? 0),
      (0...65535).contains(r.sample?.sampledMinSP ?? 0),
      (0...256).contains(r.sample?.backgroundIndices ?? 0)
    else { return nil }
    if let peak = r.sample?.peak {
      guard (0..<144).contains(peak.scanline), [8, 16].contains(peak.height), peak.frame >= 0,
        peak.contributors.count == r.sample?.line,
        Set(peak.contributors.map(\.slot)).count == peak.contributors.count,
        peak.contributors.allSatisfy({ (0..<40).contains($0.slot) && (0...255).contains($0.tile) })
      else { return nil }
    }
    if let banks = r.banks {
      guard banks.count <= 512, Set(banks.map(\.index)).count == banks.count,
        banks.allSatisfy({ (1...511).contains($0.index) && (0...16384).contains($0.used) })
      else { return nil }
    }
    return r
  }
  func matches(_ other: Self) -> Bool {
    guard let mode, let route, let frames, let firstFrame,
      let sha = romSHA256, let prev = other.romSHA256,
      PrivateFiles.validDigest(sha), PrivateFiles.validDigest(prev)
    else { return false }
    return mode == other.mode && route == other.route && frames == other.frames
      && firstFrame == other.firstFrame
  }
  static func label(_ n: Int?) -> String { n.map(String.init) ?? "unknown" }
  var warning: Bool { (sample?.line ?? 0) > 10 }
  var context: String {
    let r = Self.label
    return """
      \(mode ?? "unknown") · \(scenario ?? route ?? "unknown") · \(r(frames)) periods. Linked fixed ROM \(r(rom))/16384 bytes, static WRAM \(r(staticWRAM))/8192 bytes. Sampled sprites \(r(sample?.sprites))/40, peak per line \(r(sample?.line))/10, longest \(r(sample?.longest)) cycles. These observations cover only this run.
      """
  }
}

extension Project {
  var template: String {
    if metasprite != nil { return "World with metasprite" }
    if files[collisionFile] != nil { return "Layers" }
    if files[guardFile] != nil { return "Guards" }
    if hasRules { return "Relay Rules" }
    if files[worldFile] != nil { return "Relay format" }
    return files[roomFile] != nil ? "Single room" : "Unknown"
  }
  func withBudget(_ packet: Evidence) -> Evidence {
    var packet = packet
    if includeBudget, revision == measuredRevision, let measuredInputs,
      (try? BuildInputs(root).digest) == measuredInputs,
      let report = CartridgeReport.read(measurement)
    {
      packet.attachments["Cartridge sample"] = report.context
    }
    includeBudget = false
    return packet
  }
}

struct BudgetView: View {
  @ObservedObject var p: Project
  var r: CartridgeReport? { CartridgeReport.read(p.measurement) }
  var previous: CartridgeReport? { CartridgeReport.read(p.previousMeasurement) }
  func row(_ title: String, _ n: Int?, _ limit: Int? = nil, _ unit: String = "") -> some View {
    HStack {
      Text(title)
      Spacer()
      Text(CartridgeReport.label(n) + (limit.map { " / \($0)" } ?? "") + " " + unit)
        .monospacedDigit()
    }.accessibilityElement(children: .combine)
  }
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 12) {
        Text("Cartridge").font(.title.bold())
        if p.inspection {
          Text("This is a source snapshot. Measure a saved game with a compatible RGB toolchain.")
        } else {
          HStack {
            Button("Measure 300 frames") { p.command(["stats", "--frames", "300", "--json"]) }
            ForEach(["smoke", "route"], id: \.self) { key in
              let path = "tests/" + key + ".json"
              if FileManager.default.fileExists(atPath: p.root.appendingPathComponent(path).path) {
                Button("Run " + key) { p.command(["stats", "--scenario", path, "--json"]) }
              }
            }
          }.disabled(p.busy)
        }
        if let r {
          overview(r)
          Divider()
          sizes(r)
          Divider()
          samples(r)
          if let peak = r.sample?.peak { contributors(peak) }
          comparison(r)
          Toggle("Offer this report in the next Codex review", isOn: $p.includeBudget).disabled(
            p.measuredRevision != p.revision)
        } else {
          Text("Measure a saved game to inspect the cartridge and see which sprites share a line.")
        }
      }.padding(18)
    }
  }

  @ViewBuilder private func overview(_ r: CartridgeReport) -> some View {
    if p.measuredRevision != p.revision {
      Label("Older revision · measure again before sharing", systemImage: "clock")
        .foregroundStyle(.orange)
    }
    let mode = r.mode ?? "unknown"
    let route = r.scenario ?? r.route ?? "unknown"
    Text("\(p.template) · \(mode) · \(route)")
    Text("ROM " + (r.romSHA256 ?? "unknown")).font(.caption.monospaced()).textSelection(
      .enabled)
    row("First period", r.firstFrame)
    row("Periods sampled", r.frames)
    row("Periods without picture", r.missed)
  }

  @ViewBuilder private func sizes(_ r: CartridgeReport) -> some View {
    Text("Linked sizes and hardware limits").font(.headline)
    row("Fixed ROM", r.rom, 16384, "B")
    row("Cartridge including padding", r.cartridge, nil, "B")
    row("Static work RAM", r.staticWRAM, 8192, "B")
    row("Save RAM", r.sram, nil, "B")
    if let banks = r.banks, !banks.isEmpty {
      ForEach(banks, id: \.index) { bank in
        row("Bank \(bank.index) · \(16384-bank.used) B free", bank.used, 16384, "B")
      }
    } else {
      Text("Switched banks · unknown")
    }
    Text(
      p.colorSource == nil || p.index.colors == nil
        ? "DMG · 4 shades per palette" : "CGB · 8 background and 8 sprite palettes")
  }

  @ViewBuilder private func samples(_ r: CartridgeReport) -> some View {
    Text("Sampled peaks · this run only").font(.headline)
    row("Lowest stack pointer", r.sample?.sampledMinSP, nil, "address")
    row("Background map indices", r.sample?.backgroundIndices, 256)
    row("Sprites overlapping the screen vertically", r.sample?.sprites, 40)
    row("Sprites on one line", r.sample?.line, 10)
    row("Longest interval", r.sample?.longest, r.sample?.normal, "cycles")
    row("Intervals over budget", r.sample?.stretched)
    if r.warning {
      Label(
        "Scanline limit exceeded. Later slots can disappear.",
        systemImage: "exclamationmark.triangle.fill"
      ).foregroundStyle(.orange)
    }
  }

  @ViewBuilder private func contributors(_ peak: CartridgeReport.Peak) -> some View {
    Text("Line \(peak.scanline) · picture \(peak.frame) · \(peak.height) px sprites").font(
      .headline)
    ForEach(peak.contributors) { item in
      HStack {
        Text("Slot \(item.slot) · (\(item.x), \(item.y))")
        Spacer()
        if p.world?.art.indices.contains(item.tile) == true
          && p.revision == p.measuredRevision && peak.height == 8
        {
          Button("Tile \(item.tile)") {
            p.selectArt(item.tile)
            p.section = .art
          }
        } else {
          Text("Tile \(item.tile) · source unknown")
        }
      }
    }
  }

  @ViewBuilder private func comparison(_ r: CartridgeReport) -> some View {
    if let previous {
      Divider()
      if r.matches(previous), let current = r.sample?.line, let old = previous.sample?.line {
        Text("Previous comparable peak \(old) → \(current) sprites per line")
      } else {
        Text("No comparable measurement. Match the route, build mode and interval.")
      }
    }
  }
}
