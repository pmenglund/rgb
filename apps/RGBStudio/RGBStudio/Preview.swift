// SPDX-License-Identifier: MIT
import SwiftUI

struct PreviewResult {
  let before, after: Data?
  let summary: String
  let budget: String
  let report: Data
  let passed: Bool
  let proposal: UUID

  static func sampleSummary(_ info: [String: Any]) -> String {
    guard let data = info["samples"] as? [String: Any], data["mode"] as? String == "inspection",
      data["first"] as? Int == 1, let last = data["last"] as? Int, (1...3600).contains(last)
    else { return "Different or incomplete frame intervals. No comparable sample." }
    func pair(_ field: String, _ limit: Int) -> String {
      guard let values = data[field] as? [Int], values.count == 2,
        values.allSatisfy({ (0...limit).contains($0) })
      else { return "unknown" }
      return "\(values[0]) → \(values[1])"
    }
    return
      "Inspection · same inputs · frames 1–\(last)\nLowest stack pointer \(pair("min_sp",65535)) · sprites \(pair("sprites",40)) / 40 · per line \(pair("peak_line",40)) / 10"
  }

  static func compare(
    _ change: ChangeSet, build: URL, capture: Handoff, recording: URL, imageID: String
  ) throws -> Self {
    let map = try BuildMap(authorized: build, for: capture.capture.state)
    try ensureStudio(
      map.receipt.revision == capture.revision && imageID.hasPrefix("sha256:")
        && PrivateFiles.validDigest(String(imageID.dropFirst(7))), "Select a pinned offline image.")
    var inputs = [String: Data]()
    for (name, hash) in map.inputs {
      let bytes = try SourceFile.read(name, in: map.source).bytes
      try ensureStudio(bytes.fingerprint == hash)
      inputs[name] = change.after[name] ?? bytes
    }
    try ensureStudio(change.paths.allSatisfy { inputs[$0] != nil })
    let payload = try JSONEncoder().encode(inputs)
    try ensureStudio(payload.count <= 4 * 1024 * 1024)
    let docker = URL(fileURLWithPath: "/Applications/Docker.app/Contents/Resources/bin/docker")
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    let privateRoot = try PrivateFiles.folder("Previews")
    let folder = privateRoot.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(
      at: folder, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    defer { try? FileManager.default.removeItem(at: folder) }
    let args = [
      "--host", "unix://" + home + "/.docker/run/docker.sock", "--config", folder.path,
      "run", "--platform", "linux/amd64", "--rm", "--pull", "never", "--network", "none",
      "--read-only",
      "--user", "65534:65534", "--cap-drop", "ALL", "--security-opt", "no-new-privileges",
      "--pids-limit", "80", "--memory", "2g", "--cpus", "2", "--tmpfs",
      "/work:rw,nosuid,nodev,exec,size=768m,mode=1777",
      "--log-driver", "none", "-i", imageID,
    ]
    let probe = try Run.execute(docker, args + ["probe"], limit: 128, timeout: 15)
    try ensureStudio(
      probe == Data("isolated-v1\n".utf8), "Isolation unavailable. Preview disabled.")
    let output = try Run.execute(docker, args + ["build"], input: payload, limit: 131072)
    let result = try JSONDecoder().decode([String: Data].self, from: output)
    guard let rom = result["rom"], let layout = result["descriptor"], rom.count == 32768,
      layout.count <= 16384,
      let json = try JSONSerialization.jsonObject(with: layout) as? [String: Any],
      json["rom_sha256"] as? String == rom.fingerprint
    else { throw StudioError("Invalid preview artifacts.") }
    try PrivateFiles.write(rom, at: folder.appendingPathComponent("game.gb"))
    try PrivateFiles.write(layout, at: folder.appendingPathComponent("game.inspect.json"))
    let report = try Run.execute(
      Run.helper("studio-compare"), [build.path, recording.path, folder.path], showErrors: true)
    guard let info = try JSONSerialization.jsonObject(with: report) as? [String: Any],
      info["original"] as? String == capture.capture.state.rom,
      info["candidate"] as? String == rom.fingerprint,
      let a = info["before"] as? Int, let b = info["after"] as? Int,
      let pass = info["pass"] as? Bool
    else { throw StudioError("Could not verify comparison identities.") }
    let summary =
      b == 0
      ? "Latch never opened."
      : "First open frame \(a) → \(b) · \(b-a) frames · \(pass ? "Clear and crossed" : "Regression")"
    return PreviewResult(
      before: try? SourceFile.read("before.png", in: folder).bytes,
      after: try? SourceFile.read("after.png", in: folder).bytes, summary: summary,
      budget: sampleSummary(info), report: report,
      passed: pass, proposal: change.id)
  }
}

extension Project {
  func preview(_ change: ChangeSet) {
    handle {
      try verifyDisk()
      guard let packet = captured, let build = buildFolder, change.revision == revision else {
        throw StudioError("Open a captured Pressure Plate build to try this repair.")
      }
      let chooser = NSOpenPanel()
      chooser.canChooseFiles = false
      chooser.canChooseDirectories = true
      chooser.message =
        "Choose the original Pocket replay through the crossing. For battery games include the private initial.sav copy in that folder."
      let included = PrivateFiles.base.appendingPathComponent("Replays/" + packet.capture.state.rom)
      let recording: URL
      if FileManager.default.fileExists(atPath: included.appendingPathComponent("replay.json").path)
      {
        let confirm = NSAlert()
        confirm.messageText = "Which recording should Try use?"
        confirm.informativeText =
          "The included example starts from power on and crosses the doorway. Your paused game is unchanged."
        confirm.addButton(withTitle: "Use Included Example")
        confirm.addButton(withTitle: "Choose Recording…")
        confirm.addButton(withTitle: "Cancel")
        switch confirm.runModal() {
        case .alertFirstButtonReturn: recording = included
        case .alertSecondButtonReturn:
          guard chooser.runModal() == .OK, let selected = chooser.url else { return }
          recording = selected
        default: return
        }
      } else {
        guard chooser.runModal() == .OK, let selected = chooser.url else { return }
        recording = selected
      }
      let image: String
      if let pinned = Bundle.main.url(forResource: "preview-image", withExtension: "txt") {
        image = try String(contentsOf: pinned, encoding: .utf8)
      } else {
        let panel = NSOpenPanel()
        panel.message = "Select the image ID file made by the trusted preview setup script."
        guard panel.runModal() == .OK, let url = panel.url else { return }
        image = String(
          decoding: try SourceFile.read(
            url.lastPathComponent, in: url.deletingLastPathComponent(), limit: 80
          ).bytes, as: UTF8.self)
      }
      let id = image.trimmingCharacters(in: .whitespacesAndNewlines)
      comparison = nil
      busy = true
      status = "Checking isolation and comparing in a separate run…"
      Task {
        defer { busy = false }
        do {
          let result = try await Task.detached {
            try PreviewResult.compare(
              change, build: build, capture: packet, recording: recording, imageID: id)
          }.value
          try verifyDisk()
          guard pending?.id == result.proposal && revision == change.revision else {
            throw StudioError("Preview expired.")
          }
          comparison = result
          status = result.summary
        } catch { status = error.localizedDescription }
      }
    }
  }

  func saveRegression(_ result: PreviewResult) {
    handle {
      let dialog = NSSavePanel()
      dialog.nameFieldStringValue = "Door crossing.json"
      dialog.message =
        "Save new assertions for this input schedule. Expect the latch at (7, 9), a clear doorway on the first open frame, unchanged surrounding pixels and successful crossing."
      guard dialog.runModal() == .OK, let url = dialog.url else { return }
      try PrivateFiles.write(result.report, at: url)
      status = "Saved comparison assertions. Keep the original recording private."
    }
  }
}
