// SPDX-License-Identifier: MIT
import AppKit
import SwiftUI

let worldFile = "assets/studio.json"
let roomFile = "assets/rooms/start.json"
let artFile = "assets/tiles.png"
let playerFile = "assets/player.png"
let settingsFile = ".rgb-studio/settings.json"

enum Section: String, CaseIterable, Identifiable {
    case room = "Rooms", art = "Sprites", code = "Rust", budget = "Cartridge"
    var id: String { rawValue }
    var icon: String {
        switch self {
        case .room: return "square.grid.3x3"
        case .art: return "paintbrush"
        case .code: return "chevron.left.forwardslash.chevron.right"
        case .budget: return "memorychip"
        }
    }
}

@MainActor final class Project: ObservableObject {
    let root: URL
    let epoch = UUID()
    let identity: UInt64
    let inspection: Bool
    var original: [String:SourceFile] = [:]
    @Published var files: [String:Data] = [:]
    @Published var tile = 2
    @Published var room = 0
    @Published var cell = 0
    @Published var slot = -1
    @Published var terrainVisible = true
    @Published var collisionVisible = false
    @Published var guides = false
    @Published var locked = false
    @Published var selectedPixels = Set<Int>()
    @Published var section: Section = .room
    @Published var source = "src/game.rs"
    @Published var status = ""
    @Published var captured: Handoff?
    @Published var selectedLink: SourceLink?
    @Published var evidence: Evidence?
    @Published var zoom = 1.0
    @Published var revision: UInt64 = 0
    @Published var undos = [ChangeSet]()
    @Published var redos = [ChangeSet]()
    @Published var pending: ChangeSet?
    @Published var busy = false
    @Published var comparison:PreviewResult?
    var buildFolder:URL?
    var trusted = false
    @Published var showLog = false
    @Published var measurement:Data?
    @Published var previousMeasurement:Data?
    @Published var includeBudget = false
    @Published var measuredRevision:UInt64?
    @Published var buildLog = ""
    var saved: [String:Data] { original.mapValues(\.bytes) }
    var dirty: Bool { files != saved }
    var name: String { root.lastPathComponent }
    var rust: [String] { files.keys.filter{$0.hasSuffix(".rs")}.sorted() }
    var mapFile: String { files[worldFile] == nil ? roomFile : worldFile }
    func text(_ file:String) -> String { String(decoding:files[file] ?? Data(),as:UTF8.self) }

    init(root:URL) throws {
        self.root = root
        var st = stat()
        try ensureStudio(lstat(root.path,&st)==0 && st.st_mode & S_IFMT == S_IFDIR,"Choose an unlinked game folder.")
        identity = st.st_ino
        try SaveTransaction(root:root,identity:st.st_ino).recover()
        let marker = try SourceFile.read(".rgb-project",in:root,limit:64).bytes
        inspection = marker == Data("rgb-inspection-copy-v1\n".utf8)
        try ensureStudio(inspection || ["rgb-starter-v1\n","rgb-starter-v2\n"].contains(String(decoding:marker,as:UTF8.self)),
                         "Choose a game created with RGB.")
        let prefix = inspection ? "examples/pressure-plate-rom/" : ""
        let candidates = inspection ? [] : [roomFile,worldFile,playerFile,artFile,settingsFile,guardFile,collisionFile]
        for file in candidates + ["game.rs","lib.rs","inspect_fields.rs","art.rs","inspection.rs"].map({prefix+"src/"+$0}) {
            guard FileManager.default.fileExists(atPath:root.appendingPathComponent(file).path) else { continue }
            original[file] = try SourceFile.read(file,in:root)
        }
        files = saved
        guard let main = rust.first(where:{$0.hasSuffix("game.rs")}) ?? rust.first else { throw StudioError("Missing game source.") }
        source = main
        if files[mapFile] == nil { section = .code }
    }
    func handle(_ action:() throws -> Void) {
        do { try action() } catch { status = error.localizedDescription }
    }
    func focus(_ packet:Handoff, map:BuildMap) throws {
        guard packet.revision == map.receipt.revision, let target = map.targets.first(where:{$0.id==packet.selection}),
              let link = target.links.first(where:{$0.symbol == packet.symbol}) ?? target.links.last
        else { throw StudioError("No matching source. Choose the recorded build.") }
        _ = try map.excerpt(link)
        try ensureStudio(files[link.file]?.fingerprint == map.inputs[link.file] &&
            (try? SourceFile.read(link.file,in:root)) == original[link.file],
            "Captured revision \(packet.revision.prefix(10)) differs from this draft. Rebuild before following the link.")
        source = link.file
        selectedLink = link
        captured = packet
        section = .code
        status = target.summary(packet.capture.state)
    }
    func edit(_ bytes:Data, file:String) {
        guard files[file] != bytes else { return }
        handle { try apply(change("Edit "+file,[file:bytes]),reviewed:false) }
    }
}
