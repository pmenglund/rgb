// SPDX-License-Identifier: MIT
import AVFoundation
import SwiftUI

let audioFile = "assets/audio.json"
struct Voice: Codable, Identifiable, Equatable {
  var id = UUID().uuidString
  var name = "Pulse"
  var channel = 0, duty = 2, volume = 10, decay = 0, sweep = 0, noise = 35
  var wave = Array(0...15) + Array((0...15).reversed())
  static let names = ["Pulse 1", "Pulse 2", "Wave", "Noise"]
}
struct SoundStep: Codable, Equatable {
  var ticks = 8, pitch = 1750
  var voice = Voice()
}
struct SoundAsset: Codable, Identifiable, Equatable {
  var id = UUID().uuidString
  var name: String
  var priority = 1
  var steps = [SoundStep]()
  var ticks: Int { steps.reduce(0) { $0 + $1.ticks } }
}
struct MusicCell: Codable, Equatable {
  var row, channel, pitch: Int
  var instrument: String
  var volume: Int?
}
struct Pattern: Codable, Identifiable, Equatable {
  var id = UUID().uuidString
  var name: String
  var cells = [MusicCell]()
}
struct SongAsset: Codable, Identifiable, Equatable {
  var id = UUID().uuidString
  var name: String
  var tempo = 6
  var instruments = (0..<4).map { Voice(name: Voice.names[$0], channel: $0) }
  var patterns = [Pattern(name: "Pattern 1")]
  var order = [String]()
  var loopStart = 0
  init(name: String) {
    self.name = name
    order = [patterns[0].id]
  }
  var ticks: Int { order.count * 64 * tempo }
}
struct AudioLink: Codable, Equatable {
  var target, event: String
  var sound, music: String?
  var track: String? { music?.split(separator: ":").dropFirst().first.map(String.init) }
  func uses(_ id: String) -> Bool { sound == id || track == id }
}
struct AudioBook: Codable, Equatable {
  var version: Int
  var sounds: [SoundAsset]
  var songs: [SongAsset]
  var bindings: [AudioLink]
  func data() throws -> Data {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys, .prettyPrinted, .withoutEscapingSlashes]
    let pretty = try encoder.encode(self)
    if pretty.count <= 1_048_576 { return pretty }
    encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
    return try encoder.encode(self)
  }
  func link(_ target: String, _ event: String) -> AudioLink {
    bindings.first { $0.target == target && $0.event == event }
      ?? AudioLink(target: target, event: event)
  }
  func resolved(_ target: String, _ event: String, _ parent: String? = nil) -> AudioLink {
    var l = link(target, event)
    for key in [parent, "default"].compactMap({ $0 }) {
      let fallback = link(key, event)
      l.sound = l.sound ?? fallback.sound
      l.music = l.music ?? fallback.music
    }
    return l
  }
  mutating func set(_ l: AudioLink) {
    bindings.removeAll { $0.target == l.target && $0.event == l.event }
    if l.sound != nil || l.music != nil { bindings.append(l) }
  }
  mutating func copyLinks(_ source: String, _ dest: String) {
    for var link in bindings where link.target == source {
      link.target = dest
      set(link)
    }
  }
  mutating func replaceUses(_ id: String, with new: String) {
    for i in bindings.indices {
      if bindings[i].sound == id { bindings[i].sound = new }
      if bindings[i].track == id, let op = bindings[i].music?.split(separator: ":").first {
        bindings[i].music = String(op) + ":" + new
      }
    }
  }
}
struct AudioReport: Decodable {
  struct Entry: Decodable { let bytes, ticks, channels, offset: Int }
  let size, free: Int
  let assets: [String: Entry]
}
enum AudioPipe {
  static func request(_ world: Data, _ audio: Data, _ options: [String: Any] = [:]) throws -> Data {
    var options = options
    options["version"] = 1
    var input = Data()
    for part in [world, audio, try JSONSerialization.data(withJSONObject: options)] {
      var size = UInt32(part.count).littleEndian
      withUnsafeBytes(of: &size) { input.append(contentsOf: $0) }
      input.append(part)
    }
    return input
  }
  static func check(_ w: Data, _ a: Data) throws -> AudioReport {
    let bytes = try Run.execute(
      Run.helper("rgb-studio"), ["audio"], input: request(w, a), limit: 1_048_576, timeout: 10,
      showErrors: true)
    return try JSONDecoder().decode(AudioReport.self, from: bytes)
  }
}

@MainActor final class Audition: ObservableObject {
  private var generation = UUID()
  private var player: AVAudioPlayer?
  private var next: AVAudioPlayer?
  private var command: CommandHandle?
  @Published var paused = false
  @Published var active = false
  var tick: Int { start + Int((player?.currentTime ?? 0) * 64) }
  private var start = 0
  func stop() {
    generation = UUID()
    command?.stop()
    command = nil
    next?.stop()
    next = nil
    player?.stop()
    player = nil
    paused = false
    active = false
  }
  func toggle() {
    guard let player else { return }
    if paused {
      player.play()
      if let next {
        next.play(atTime: player.deviceCurrentTime + player.duration - player.currentTime)
      }
    } else {
      next?.pause()
      player.pause()
    }
    paused.toggle()
  }
  static func wav(_ pcm: Data) -> Data {
    var wav = Data("RIFF".utf8)
    func number(_ n: Int, _ count: Int = 4) {
      for i in 0..<count { wav.append(UInt8(truncatingIfNeeded: n >> (8 * i))) }
    }
    number(pcm.count + 36)
    wav.append(Data("WAVEfmt ".utf8))
    number(16)
    number(1, 2)
    number(2, 2)
    number(48000)
    number(192000)
    number(4, 2)
    number(16, 2)
    wav.append(Data("data".utf8))
    number(pcm.count)
    wav.append(pcm)
    return wav
  }
  func play(
    _ p: Project, book: AudioBook, sound: String = "", song: String = "", from: Int = 0, ticks: Int,
    loop: Bool = false, mask: Int = 15, repeatAt: Int? = nil, event: [String: Any]? = nil
  ) {
    stop()
    guard ticks > 0, let w = p.files[worldFile] else {
      p.status = "Add a step or note to audition."
      return
    }
    let token = generation
    active = true
    start = from
    Task {
      do {
        let helper = try Run.helper("rgb-studio")
        let data = try book.data()
        let stopAt = from + ticks
        let restart = repeatAt ?? from
        var position = from
        // Keep at most two windows of PCM. Pre-render and schedule the next
        // window against the device clock while the current window plays.
        while token == generation {
          let count = min(stopAt - position, 4096)
          let handle = CommandHandle()
          command = handle
          var options: [String: Any] = [
            "song": song, "sound": sound, "start": position, "ticks": count, "channels": mask,
          ]
          options["event"] = event
          let input = try AudioPipe.request(w, data, options)
          let pcm = try await Task.detached {
            try Run.execute(
              helper, ["audio"], input: input, limit: 4096 * 3000, timeout: 30, showErrors: true,
              handle: handle)
          }.value
          guard token == generation else { return }
          command = nil
          try ensureStudio(pcm.count == count * 3000, "Preview did not finish.")
          let output = try AVAudioPlayer(data: Self.wav(pcm))
          let repeating = loop && position == restart && position + count == stopAt
          output.numberOfLoops = repeating ? -1 : 0
          try ensureStudio(output.prepareToPlay(), "Audio device unavailable.")
          if let current = player {
            next = output
            if !paused {
              let when = current.deviceCurrentTime + max(0, current.duration - current.currentTime)
              try ensureStudio(output.play(atTime: when), "Could not schedule audio.")
            }
            while token == generation && (paused || current.isPlaying) {
              try await Task.sleep(for: .milliseconds(15))
            }
            guard token == generation else { return }
            next = nil
          } else {
            try ensureStudio(output.play(), "No audio output available.")
          }
          player = output
          start = position
          position += count
          if position == stopAt {
            if !loop || repeating { break }
            position = restart
          }
        }
        while token == generation && (paused || player?.isPlaying == true) {
          try await Task.sleep(for: .milliseconds(40))
        }
        if token == generation { stop() }
      } catch {
        if token == generation {
          stop()
          p.status = error.localizedDescription
        }
      }
    }
  }
}

extension LibraryEntry { var audioAsset: Bool { kind == "sound" || kind == "song" } }
extension Project {
  var audio: AudioBook? {
    guard let bytes = files[audioFile] else { return nil }
    if audioCache?.0 != bytes {
      audioCache = try? (bytes, JSONDecoder().decode(AudioBook.self, from: bytes))
    }
    return audioCache?.1
  }
  var audioReport: AudioReport? {
    guard let w = files[worldFile], let a = files[audioFile] else { return nil }
    if reportCache?.0 != w || reportCache?.1 != a {
      reportCache = try? (w, a, AudioPipe.check(w, a))
    }
    return reportCache?.2
  }
  func audioEdit(
    _ title: String, _ book: AudioBook, review: String? = nil, settings: LibrarySettings? = nil
  ) throws {
    guard book != audio, let w = files[worldFile] else { return }
    try ensureStudio(!self.settings.actorsLocked, "Unlock actors before editing shared audio.")
    let bytes = try book.data()
    let report = try AudioPipe.check(w, bytes)
    var changes = [audioFile: bytes]
    if let settings { changes[settingsFile] = try settingsData(nil, settings) }
    let edit = try change(title, changes, details: review ?? "")
    if review != nil {
      pending = edit
    } else {
      try apply(edit)
      reportCache = (w, bytes, report)
    }
  }
  func newAudio(_ group: String, _ parent: String, copy: LibraryEntry? = nil) {
    let song = group == "Music"
    let kind = song ? "song" : "sound"
    guard var book = audio,
      let name = nameDialog(
        copy == nil ? "New " + kind : "Duplicate " + kind,
        copy.map { $0.name + " copy" } ?? "Untitled")
    else { return }
    let id = UUID().uuidString
    if song {
      var item = book.songs.first { $0.id == copy?.key } ?? SongAsset(name: name)
      item.id = id
      item.name = name
      book.songs.append(item)
    } else {
      var item = book.sounds.first { $0.id == copy?.key } ?? SoundAsset(name: name)
      item.id = id
      item.name = name
      book.sounds.append(item)
    }
    let key = kind + ":" + id
    handle {
      var org = try librarySettings()
      if !parent.isEmpty { org.membership[key] = parent }
      try audioEdit("Create " + name, book, settings: parent.isEmpty ? nil : org)
      reveal(key)
    }
  }
  func modifyAudio(_ e: LibraryEntry, _ name: String?, replacement: String? = nil) throws {
    guard var b = audio else { return }
    if let name {
      if let i = b.songs.firstIndex(where: { $0.id == e.key }) { b.songs[i].name = name }
      if let i = b.sounds.firstIndex(where: { $0.id == e.key }) { b.sounds[i].name = name }
      try audioEdit("Rename " + e.name, b)
    } else {
      let uses = b.bindings.filter { $0.uses(e.key) }
      if let replacement { b.replaceUses(e.key, with: replacement) }
      try ensureStudio(
        !b.bindings.contains { $0.uses(e.key) }, "Choose a replacement in Find Uses first.")
      b.sounds.removeAll { $0.id == e.key }
      b.songs.removeAll { $0.id == e.key }
      var org = try librarySettings()
      org.membership.removeValue(forKey: e.id)
      try audioEdit(
        "Delete " + e.name, b,
        review: "Remove \(e.name). Reassign \(uses.count) bindings. "
          + uses.map { $0.target + " · " + $0.event }.joined(separator: ", "), settings: org)
    }
  }

  func carryAudio(
    _ action: String, _ args: [String: Any], _ edits: inout [String: Data], copying: String?
  ) throws {
    guard var b = audio, let next = edits[worldFile], let before = world else { return }
    let after = try World.read(next)
    let id = args["id"] as? String ?? ""
    let newID = args["newID"] as? String ?? ""
    if action == "duplicate" { b.copyLinks("object:" + id, "object:" + newID) }
    if action == "place", let src = copying, let item = args["item"] as? [String: Any],
      let dest = item["id"] as? String
    {
      b.copyLinks("instance:" + src, "instance:" + dest)
    }
    if action == "room", let src = args["copy"] as? Int,
      let old = before.rooms.first(where: { $0.id == src }), let added = after.rooms.last,
      let dest = added.id
    {
      b.copyLinks("room:\(src)", "room:\(dest)")
      for (a, c) in zip(old.objects ?? [], added.objects ?? []) {
        if let i = a.id, let j = c.id { b.copyLinks("instance:" + i, "instance:" + j) }
      }
    }
    if ["group", "unique"].contains(action), let old = index.placements[id]?.actor.definition {
      let target = "instance:" + id
      for event in ["success", "locked", "hit"] {
        var link = b.resolved(target, event, "object:" + old)
        if action == "unique" {
          b.set(AudioLink(target: target, event: event))
          link.target = "object:" + newID
        } else {
          let other = b.resolved("object:" + newID, event)
          let local = b.link(target, event)
          if link.music == other.music {
            link.music = local.music
          } else if link.music == nil {
            link.music = "continue"
          }
          if link.sound == other.sound {
            link.sound = local.sound
          } else if link.sound == nil {
            link.sound = ""
          }
        }
        if index.placements[id]?.actor.kind == "enemy" ? event == "hit" : event != "hit" {
          b.set(link)
        }
      }
    }
    var targets = Set((after.definitions ?? []).map { "object:" + $0.id })
    targets.insert("default")
    for r in after.rooms {
      if let code = r.id { targets.insert("room:\(code)") }
      for a in r.objects ?? [] { if let id = a.id { targets.insert("instance:" + id) } }
    }
    b.bindings.removeAll { !targets.contains($0.target) }
    if b != audio { edits[audioFile] = try b.data() }
    if let bytes = edits[audioFile] ?? files[audioFile] { _ = try AudioPipe.check(next, bytes) }
  }
}
