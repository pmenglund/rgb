// SPDX-License-Identifier: MIT
import SwiftUI

struct AudioFields: View {
  @ObservedObject var p: Project
  let target, event, title: String
  var parent: String? {
    target.hasPrefix("instance:") ? p.selectedUse?.actor.definition.map { "object:" + $0 } : nil
  }
  func source(_ b: AudioBook, _ field: KeyPath<AudioLink, String?>) -> String {
    if b.link(target, event)[keyPath: field] != nil { return "Local" }
    if let parent, b.link(parent, event)[keyPath: field] != nil {
      return p.index.entries[parent]?.name ?? "Object"
    }
    if b.link("default", event)[keyPath: field] != nil { return "Starter default" }
    return field == \AudioLink.sound ? "Silent" : "Continue"
  }
  func preview(_ b: AudioBook, _ item: AudioLink) -> (
    effect: SoundAsset?, origin: String, song: String?, suppressed: Int, context: [String: Any]?
  ) {
    var candidates = [item.sound]
    let here = p.nav.roomID ?? p.world?.rooms.first?.id ?? 0
    var context: [String: Any] = [
      "room": here, "action": String(item.music?.split(separator: ":").first ?? "continue"),
    ]
    var base = b.link("room:\(here)", "enter").track
    if let dest = p.selectedUse?.actor.destination, event == "success", dest != here {
      context["destination"] = dest
      let arrival = b.link("room:\(dest)", "enter")
      candidates += [arrival.sound, b.link("room:\(here)", "leave").sound]
      if arrival.music == "stop" { base = nil } else if let track = arrival.track { base = track }
    }
    let sounds = candidates.enumerated().compactMap { index, id in
      b.sounds.first { $0.id == id }.map { (index, $0) }
    }
    let winner = sounds.min { a, z in
      (-a.1.priority, a.0) < (-z.1.priority, z.0)
    }
    let origin = ["Object", "Arrival", "Departure"][winner?.0 ?? 0]
    return (
      winner?.1, origin, item.track ?? base ?? b.link("room:\(here)", "enter").track,
      max(0, sounds.count - 1),
      event == "enter" ? nil : context
    )
  }
  func field(_ b: AudioBook, _ key: WritableKeyPath<AudioLink, String?>) -> Binding<String> {
    Binding(
      get: { b.link(target, event)[keyPath: key] ?? "@inherit" },
      set: { value in
        var edited = b
        var item = b.link(target, event)
        item[keyPath: key] = value == "@inherit" ? nil : value
        edited.set(item)
        p.handle { try p.audioEdit("Change " + event + " audio", edited) }
      })
  }
  func promote(_ b: AudioBook, _ object: String, _ fields: [WritableKeyPath<AudioLink, String?>]) {
    var edited = b
    var local = b.link(target, event)
    var shared = b.link(object, event)
    for key in fields where local[keyPath: key] != nil {
      shared[keyPath: key] = local[keyPath: key]
      local[keyPath: key] = nil
    }
    edited.set(shared)
    edited.set(local)
    let affected = p.index.uses[String(object.dropFirst(7)), default: []].map { use in
      let id = "instance:" + use.id
      let before = b.resolved(id, event, object)
      let after = edited.resolved(id, event, object)
      return use.label + (before == after ? " · unchanged" : " · changes")
    }
    p.handle {
      try p.audioEdit(
        "Apply \(event) audio to object", edited, review: affected.joined(separator: "\n"))
    }
  }
  func clone(_ b: AudioBook, id: String, track: Bool) {
    var b = b
    var link = b.link(target, event)
    let newID = UUID().uuidString
    if track, var item = b.songs.first(where: { $0.id == id }) {
      item.id = newID
      item.name += " copy"
      b.songs.append(item)
      let command = b.resolved(target, event, parent).music?.split(separator: ":").first ?? "play"
      link.music = String(command) + ":" + newID
    } else if var item = b.sounds.first(where: { $0.id == id }) {
      item.id = newID
      item.name += " copy"
      b.sounds.append(item)
      link.sound = newID
    } else {
      return
    }
    b.set(link)
    p.handle {
      try p.audioEdit("Duplicate and assign here", b)
      p.reveal((track ? "song:" : "sound:") + newID)
    }
  }
  var body: some View {
    if let b = p.audio {
      let item = b.resolved(target, event, parent)
      let local = b.link(target, event)
      let sound = b.sounds.first { $0.id == item.sound }
      let song = b.songs.first { $0.id == item.track }
      VStack(alignment: .leading, spacing: 6) {
        Label(title, systemImage: "speaker.wave.2").font(.headline)
        if !p.standardBehavior && !target.hasPrefix("room:") {
          Text("Custom Rust · inspect the handler to verify which events it publishes.")
            .foregroundStyle(.orange)
          Button("Open Code") { p.reveal("file:" + interactionFile) }
        } else {
          if p.settings.actorsLocked { Text("Unlock actors to edit bindings.").font(.caption) }
          let inheritable = target != "default" && !target.hasPrefix("room:")
          Group {
            Picker("Sound", selection: field(b, \.sound)) {
              Text(
                inheritable
                  ? "Inherit" + (local.sound == nil ? " · " + (sound?.name ?? "Silent") : "")
                  : "Unset · Silent"
              ).tag(
                "@inherit")
              Text("Silent").tag("")
              ForEach(b.sounds) { s in Text(s.name).tag(s.id) }
            }
            if event != "leave" {
              Picker("Music", selection: field(b, \.music)) {
                Text(
                  !inheritable
                    ? "Unset · Continue"
                    : "Inherit"
                      + (local.music == nil
                        ? " · " + (song?.name ?? (item.music == "stop" ? "Stop" : "Continue")) : "")
                ).tag("@inherit")
                Text("Continue").tag("continue")
                Text("Stop").tag("stop")
                if event != "enter" { Text("Return to room music").tag("return") }
                ForEach(b.songs) { s in
                  Text("Play · " + s.name).tag("play:" + s.id)
                  Text("Restart · " + s.name).tag("restart:" + s.id)
                  if event != "enter" { Text("Play once · " + s.name).tag("once:" + s.id) }
                }
              }
            }
          }.disabled(p.settings.actorsLocked)
          if let dest = p.selectedUse?.actor.destination, event == "success" {
            let policy = b.link("room:\(dest)", "enter")
            let name =
              b.songs.first { $0.id == policy.track }?.name
              ?? (policy.music == "stop" ? "Stop" : "Continue")
            Text(
              item.music == nil || item.music == "continue"
                ? "Destination · " + name : "Door overrides destination · " + name
            ).font(.caption)
          }
          let result = preview(b, item)
          if result.suppressed > 0, let winner = result.effect {
            Text("\(result.origin) plays \(winner.name) · \(result.suppressed) suppressed").font(
              .caption)
          }
          Text(
            "Sound · " + source(b, \.sound)
              + (event == "leave" ? "" : "   Music · " + source(b, \.music))
          ).font(.caption).foregroundStyle(.secondary)
          HStack {
            Button("Listen") {
              let once = item.music?.hasPrefix("once:") == true ? song?.ticks ?? 0 : 0
              let duration = max(
                (result.effect?.ticks ?? 0) + 32, once + 64, result.song == nil ? 0 : 256)
              p.audition.play(
                p, book: b, sound: result.effect?.id ?? "", song: item.track ?? "",
                ticks: duration + (result.context == nil ? 0 : 32), event: result.context)
            }.disabled(result.effect == nil && result.song == nil)
            Button("Stop") { p.audition.stop() }
            Menu("Edit") {
              if let sound { Button("Open " + sound.name) { p.reveal("sound:" + sound.id) } }
              if let song { Button("Open " + song.name) { p.reveal("song:" + song.id) } }
              if !p.settings.actorsLocked {
                if let sound {
                  Button("Duplicate sound and assign here") { clone(b, id: sound.id, track: false) }
                }
                if let song {
                  Button("Duplicate song and assign here") { clone(b, id: song.id, track: true) }
                }
                if let parent {
                  Button("Apply sound to object…") { promote(b, parent, [\.sound]) }.disabled(
                    local.sound == nil)
                  Button("Apply music to object…") { promote(b, parent, [\.music]) }.disabled(
                    local.music == nil)
                  Button("Apply event audio to object…") { promote(b, parent, [\.sound, \.music]) }
                }
                if local.sound != nil {
                  Button("Reset sound") { field(b, \.sound).wrappedValue = "@inherit" }
                }
                if local.music != nil {
                  Button("Reset music") { field(b, \.music).wrappedValue = "@inherit" }
                }
                Button("Reset event audio") {
                  var edit = b
                  edit.set(AudioLink(target: target, event: event))
                  p.handle { try p.audioEdit("Reset event audio", edit) }
                }
              }
            }
          }.controlSize(.small)
          if let sound {
            Text("Priority · " + ["Low", "Normal", "High"][sound.priority]).font(.caption)
          }
        }
      }.id("audio-" + event)
        .background(
          p.nav.focusField == "audio-" + event ? Color.accentColor.opacity(0.1) : Color.clear)
    }
  }
}

struct AudioUses: View {
  @ObservedObject var p: Project
  let entry: LibraryEntry
  var body: some View {
    if let b = p.audio {
      let report = p.audioReport
      Label(entry.name, systemImage: entry.icon).font(.title2)
      if let report, let v = report.assets[entry.key] {
        Text("\(v.bytes) bytes · \(v.offset==0 ? "unused" : "in ROM")")
        Text(
          (0..<4).filter { v.channels & (1 << $0) != 0 }.map { Voice.names[$0] }.joined(
            separator: ", "))
        ProgressView(value: Double(report.size), total: Double(report.size + report.free))
        Text("\(report.size) audio bytes · \(report.free) free in world bank").font(.caption)
      }
      Button("Duplicate") { p.duplicate(entry) }
      Divider()
      Text("Find Uses").font(.headline)
      if p.settings.actorsLocked {
        Text("Unlock actors to change bindings or delete assets.").foregroundStyle(.orange)
      }
      let uses = b.bindings.filter { $0.uses(entry.key) }
      if uses.isEmpty { Text("No bindings").foregroundStyle(.secondary) }
      ForEach(uses.indices, id: \.self) { i in
        let link = uses[i]
        if link.target == "default" {
          DisclosureGroup("Starter default · " + link.event) {
            AudioFields(
              p: p, target: "default", event: link.event, title: "Default for " + link.event)
          }
        } else {
          let kind =
            link.target.hasPrefix("instance:")
            ? "Local override" : link.target.hasPrefix("object:") ? "Object default" : "Room event"
          Button(
            kind + " · " + (p.index.entries[link.target]?.name ?? link.target) + " · " + link.event
          ) {
            p.reveal(link.target)
            p.nav.focusField = "audio-" + link.event
          }
        }
      }
      ForEach(p.index.placements.keys.sorted(), id: \.self) { id in
        if let use = p.index.placements[id], let d = use.actor.definition {
          let events = use.actor.kind == "enemy" ? ["hit"] : ["success", "locked"]
          ForEach(events, id: \.self) { event in
            let key = "instance:" + id
            if b.resolved(key, event, "object:" + d).uses(entry.key)
              && !b.link(key, event).uses(entry.key)
            {
              Button(use.label + " · " + event + " · inherited") {
                p.reveal(key)
                p.nav.focusField = "audio-" + event
              }.buttonStyle(
                .link)
            }
          }
        }
      }
      if !uses.isEmpty && !p.settings.actorsLocked {
        Menu("Replace uses and delete…") {
          if entry.kind == "sound" {
            ForEach(b.sounds.filter { $0.id != entry.key }) { s in
              Button(s.name) { p.handle { try p.modifyAudio(entry, nil, replacement: s.id) } }
            }
          } else {
            ForEach(b.songs.filter { $0.id != entry.key }) { s in
              Button(s.name) { p.handle { try p.modifyAudio(entry, nil, replacement: s.id) } }
            }
          }
        }
      }
    }
  }
}

struct AudioTrace: View {
  @ObservedObject var p: Project
  let state: Observation
  func value(_ key: String) -> Int { state.field("game.audio_" + key)?.value ?? 0 }
  struct Request {
    let sound: SoundAsset
    let target, source: String
  }
  func requests(_ b: AudioBook) -> [Request] {
    let i = value("source")
    let code = value("event")
    let mask = value("requests")
    guard let world = p.world, world.rooms.indices.contains(i) else { return [] }
    let from = world.rooms[i]
    var result = [Request]()
    func append(_ target: String, _ event: String, _ parent: String? = nil) {
      let resolved = b.resolved(target, event, parent)
      if let s = b.sounds.first(where: { $0.id == resolved.sound }) {
        result.append(
          Request(
            sound: s, target: target,
            source: (p.index.entries[target]?.name ?? target) + " · " + event))
      }
    }
    if mask & 1 != 0, code >= 2, let actors = from.objects, actors.indices.contains((code - 2) / 2)
    {
      let obj = actors[(code - 2) / 2]
      append(
        "instance:" + (obj.id ?? ""),
        obj.kind == "enemy" ? "hit" : code % 2 == 0 ? "success" : "locked",
        obj.definition.map { "object:" + $0 })
    }
    if mask & 2 != 0, let dest = state.field("game.room_id")?.value {
      append("room:\(dest)", "enter")
    }
    if mask & 4 != 0, let id = from.id { append("room:\(id)", "leave") }
    return result.enumerated().sorted { a, z in
      (-a.element.sound.priority, a.offset) < (-z.element.sound.priority, z.offset)
    }.map { $0.element }
  }
  var body: some View {
    if state.field("game.audio_tick") != nil, let b = p.audio, let report = p.audioReport {
      let room = value("source")
      let code = value("event")
      Text("Last audio event · update \(value("update")) · tick \(value("tick"))").font(.headline)
      if p.dirty {
        Text("Source changed · rebuild to inspect.")
      } else {
        if let world = p.world, world.rooms.indices.contains(room) {
          let r = world.rooms[room]
          if code >= 2, let actors = r.objects, actors.indices.contains((code - 2) / 2) {
            let obj = actors[(code - 2) / 2]
            Button(
              (r.name ?? "Room") + " · "
                + (obj.kind == "enemy" ? "Hit" : code % 2 == 0 ? "Success" : "Locked")
            ) {
              p.reveal("instance:" + (obj.id ?? ""))
            }
          } else {
            Button("Room entry") { p.reveal("room:\(r.id ?? 0)") }
          }
        }
        let candidates = requests(b)
        ForEach(candidates.indices, id: \.self) { i in
          let request = candidates[i]
          let heard = i == 0 && value("effect") != 0
          Button(
            (heard ? "Played · " : "Suppressed · ") + request.sound.name + " · " + request.source
          ) {
            p.reveal(request.target)
          }
          if heard, let first = request.sound.steps.first {
            Button(
              "Open " + request.sound.name + " · "
                + (first.pitch == -2 ? "Rest" : Voice.names[first.voice.channel])
            ) { p.reveal("sound:" + request.sound.id) }.buttonStyle(.link)
          }
        }
        ForEach(b.songs) { s in
          if value("track") > 0 && report.assets[s.id]?.offset == value("track") {
            Button("Music · " + s.name) { p.reveal("song:" + s.id) }
          }
        }
        let count = candidates.count - (value("effect") == 0 ? 0 : 1)
        if count > 0 { Text("\(count) lower-ranked effect requests suppressed") }
      }
    }
  }
}
