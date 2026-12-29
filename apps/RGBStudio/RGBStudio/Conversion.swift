// SPDX-License-Identifier: MIT
import AppKit

extension Project {
  var canAdoptAudio: Bool {
    linked && files[audioFile] == nil && standardBehavior
      && files["src/game.rs"]?.fingerprint == RelayCopy.baseline["src/game.rs"]
  }
  var canConvert: Bool {
    world?.version == 2 && files[guardFile] == nil && files[collisionFile] == nil
      && files[interactionFile] != nil && text("src/game.rs").contains("const STRIDE: usize = 82;")
      && text("src/game.rs").contains("fn drone(") && text("src/game.rs").contains("fn save_id(")
  }
  var standardBehavior: Bool {
    guard let resources = Bundle.main.resourceURL else { return false }
    for (file, reference) in [
      (rulesFile, "starter-rules.rs"),
      (
        interactionFile, files[audioFile] == nil ? "starter-interaction.rs" : "audio-interaction.rs"
      ),
    ] {
      guard let source = files[file],
        let known = try? Data(contentsOf: resources.appendingPathComponent(reference)),
        source == known
      else { return false }
    }
    return true
  }
  func convert(to destination: URL, checkpoint: () throws -> Void = {}) async throws {
    let adopt = canAdoptAudio
    guard canConvert || adopt, !dirty, !busy, let data = files[worldFile],
      let resources = Bundle.main.resourceURL
    else { throw StudioError("Save a recognized starter before making a copy.") }
    try verifyDisk()
    let ticket = CommandHandle()
    let submitted = revision
    busy = true
    runningCommand = ticket
    defer {
      busy = false
      runningCommand = nil
    }
    let parent = destination.deletingLastPathComponent().resolvingSymlinksInPath()
    let source = root.resolvingSymlinksInPath()
    let name = destination.lastPathComponent
    let fd = open(parent.path, O_NOFOLLOW_ANY | O_DIRECTORY | O_CLOEXEC | O_RDONLY)
    guard fd >= 0 else { throw StudioError("The destination folder is unavailable.") }
    defer { close(fd) }
    var before = stat()
    try ensureStudio(
      fstat(fd, &before) == 0 && !["", ".", ".."].contains(name)
        && !name.contains("/") && parent.path != source.path
        && !parent.path.hasPrefix(source.path + "/")
        && faccessat(fd, name, F_OK, AT_SYMLINK_NOFOLLOW) != 0 && errno == ENOENT,
      "Choose a new folder outside this game.")
    let sourceFD = open(source.path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW_ANY | O_CLOEXEC)
    guard sourceFD >= 0 else { throw StudioError("Source directory unavailable.") }
    defer { close(sourceFD) }
    var opened = stat()
    try ensureStudio(
      fstat(sourceFD, &opened) == 0 && opened.st_dev == identityDevice
        && opened.st_ino == identity, "Source folder changed.")
    let converted = try adopt ? data : Author.run(data, "convert", [:]).0
    if adopt {
      let audio = try Data(contentsOf: resources.appendingPathComponent("audio-kit/" + audioFile))
      _ = try AudioPipe.check(data, audio)
    }
    try ensureStudio(try World.read(converted).version == 3)
    let temp = ".rgb-copy-" + UUID().uuidString
    let stage = parent.appendingPathComponent(temp)
    try ensureStudio(mkdirat(fd, temp, 0o700) == 0, "Cannot create a private staging folder.")
    var created = stat()
    let stageFD = openat(fd, temp, O_RDONLY | O_DIRECTORY | O_NOFOLLOW_ANY | O_CLOEXEC)
    guard stageFD >= 0 else { throw StudioError("Private staging folder unavailable.") }
    defer { close(stageFD) }
    try ensureStudio(fstat(stageFD, &created) == 0)
    func unchanged() -> Bool {
      var p = stat()
      var s = stat()
      return lstat(parent.path, &p) == 0 && p.st_dev == before.st_dev && p.st_ino == before.st_ino
        && lstat(stage.path, &s) == 0 && s.st_dev == created.st_dev && s.st_ino == created.st_ino
    }
    defer { if unchanged() { try? FileManager.default.removeItem(at: stage) } }
    status = "Copying project files and checking the compiler…"
    let job = RelayCopy(
      source: sourceFD, stage: stageFD, resources: resources, ticket: ticket,
      expected: original, adopt: adopt)
    let snapshot = try await Task.detached { try job.snapshot(writing: converted) }.value
    try checkpoint()
    try ensureStudio(unchanged(), "Destination changed during conversion.")
    status = "Verifying all copied files before opening…"
    let checked = try await Task.detached {
      let checked = try job.snapshot(writing: nil)
      try job.verifyCopy(snapshot, converted: converted)
      return checked
    }.value
    try ensureStudio(
      snapshot == checked && revision == submitted && !dirty && !ticket.cancelled,
      "Conversion cancelled or the source changed. The copy was not published.")
    try verifyDisk()
    try ensureStudio(
      unchanged() && renameatx_np(fd, temp, fd, name, UInt32(RENAME_EXCL)) == 0,
      "Could not publish this copy. Choose a new local folder.")
    status = "Verified the copy. The original is unchanged."
  }
  func offerConversion() {
    handle {
      let panel = NSSavePanel()
      panel.title = canAdoptAudio ? "Enable Audio in a Copy" : "Enable Objects in a Copy"
      panel.nameFieldStringValue = name + (canAdoptAudio ? "-audio" : "-objects")
      panel.message =
        canAdoptAudio
        ? "Keep the original game and world intact. Add assets/audio.json, src/soundtrack.rs and the audio SDK. Update game.rs, interaction.rs, inspect_fields.rs, the game and SDK libraries, and tools/rom in the copy. Modified starter code is refused. Generated targets and Git history are excluded."
        : "Copy game sources, art and tests. Replace assets/studio.json, tools/rom and tools/rom-tool in the new folder with the compatible compiler. Review custom Rust before trusting its build. Each placement gets its own object. Fixed patrols stay fixed. Generated targets and Git history are excluded."
      guard panel.runModal() == .OK, let url = panel.url else { return }
      Task {
        do {
          try await convert(to: url)
          _ = try (NSApp.delegate as? StudioApp)?.show(url)
        } catch { status = error.localizedDescription }
      }
    }
  }
}

// Collect content and filesystem identities twice. Never execute a copied program.
private struct RelayCopy: Sendable {
  struct Entry: Equatable, Sendable {
    let device: Int32
    let inode: UInt64
    let mode: UInt16
    let digest: String?
  }
  let source, stage: Int32
  let resources: URL
  let ticket: CommandHandle
  let expected: [String: SourceFile]
  let adopt: Bool
  // SHA-256 of the generated Objects starter at c663c784. Never replace custom code.
  static let baseline = [
    "src/game.rs": "98646b4ba34d258b2f18f57d112eae5b36ff21bb1ef84dbd2ce324d2fe6a7fe8",
    "src/inspect_fields.rs": "91289d6aced6bdf5beab203ba1d1ac8e161c7a723f11129c16a9c355659f1054",
    "src/interaction.rs": "15aa4f647029ac1c7a9a559ad3aa1da6346e244e3adb13b15e36c727461803f8",
    "src/lib.rs": "da6c9124ab00aa4f40ad3de951c531915bd0b5548e0b9a16b8a75e4aad98e245",
    "crates/rgb-game/src/lib.rs":
      "cc1c9e3d61e22ac81729d70c619cfff9bd127121ca10ac7bf65e4006dc9ad3be",
    "src/rules.rs": "57f8662ba8b4f1d165b484770609019a7486a09bf53e1c6ace370844a4e7e818",
    "src/inspection.rs": "1296687fdab977e1a8d67cf8db47bf8cbf59339fe9674e7b86a1369be75efe5f",
    "tools/rom/src/lib.rs": "017f825917e69a01711679ba52377e399ce3055a0b752fc80441852b3e517d12",
    "tools/rom/src/assets.rs": "4c09792eb7da91da374e07e1cb3c75dfb0917867198ed79f9337f800911b4bab",
  ]
  let kit = [
    "src/game.rs", "src/inspect_fields.rs", "src/interaction.rs", "src/lib.rs",
    "crates/rgb-game/src/lib.rs", "src/soundtrack.rs", "crates/rgb-game/src/audio.rs",
    "assets/audio.json",
  ]
  let compiler = [
    "Cargo.toml", "Cargo.lock", "src/lib.rs", "src/metasprite.rs", "src/objects.rs",
    "src/studio.rs", "src/audio.rs",
    "src/assets.rs", "src/identity.rs", "src/project.rs", "src/bin/inspect.rs",
  ]
  let flags = O_NOFOLLOW_ANY | O_RDONLY | O_NONBLOCK | O_CLOEXEC
  func compilerFiles() throws -> [String: Data] {
    var files = [String: Data]()
    for key in compiler + ["rom-tool"] {
      files[key == "rom-tool" ? "tools/rom-tool" : "tools/rom/" + key] =
        try Data(contentsOf: resources.appendingPathComponent("objects-compiler/" + key))
    }
    if adopt {
      for key in kit {
        files[key] = try Data(contentsOf: resources.appendingPathComponent("audio-kit/" + key))
      }
    }
    return files
  }
  // Open a new description on each pass so directory cursors are never shared.
  func names(_ fd: Int32) throws -> [String] {
    let copy = openat(fd, ".", flags | O_DIRECTORY)
    guard copy >= 0 else { throw StudioError("Directory changed.") }
    guard let stream = fdopendir(copy) else {
      close(copy)
      throw StudioError("Cannot enumerate project folder.")
    }
    defer { closedir(stream) }
    var result = [String]()
    while true {
      errno = 0
      guard let item = readdir(stream) else {
        try ensureStudio(errno == 0, "Cannot read project directory.")
        return result
      }
      let length = Int(item.pointee.d_namlen)
      let name = withUnsafeBytes(of: &item.pointee.d_name) {
        String(bytes: $0.prefix(length), encoding: .utf8)
      }
      guard let name, !name.isEmpty, !name.contains("/"), !name.contains("\\"),
        result.count < 8192
      else { throw StudioError("Unsupported name or project size.") }
      if name != "." && name != ".." { result.append(name) }
    }
  }
  func write(_ data: Data, _ key: String, executable: Bool = false) throws {
    let out = openat(
      stage, key, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW_ANY | O_CLOEXEC,
      mode_t(executable ? 0o700 : 0o600))
    guard out >= 0 else { throw StudioError("Cannot stage \(key).") }
    let file = FileHandle(fileDescriptor: out, closeOnDealloc: true)
    try file.write(contentsOf: data)
    try file.close()
  }
  // Only the starter's package name and Cargo lockfile record order may vary.
  // Do not invoke Cargo or project code to decide whether a game is supported.
  func validateGraph(_ graph: [String: Data]) throws {
    let ref = resources.appendingPathComponent("relay-build")
    let manifest = String(decoding: graph["Cargo.toml"] ?? Data(), as: UTF8.self)
    guard let line = manifest.split(separator: "\n").dropFirst().first, line.hasPrefix("name = \""),
      line.hasSuffix("\"")
    else { throw StudioError("Unknown Cargo package.") }
    let package = String(line.dropFirst(8).dropLast())
    try ensureStudio(
      !package.isEmpty
        && package.utf8.allSatisfy { b in
          (48...57).contains(b) || (65...90).contains(b) || (97...122).contains(b) || b == 45
            || b == 95
        }, "Invalid Relay package name.")
    var keys = ["Cargo.toml", "Cargo.lock"]
    for crate in ["rgb-game", "rgb-target", "rgb-inspect", "rgb-hal"] {
      keys.append("crates/\(crate)/Cargo.toml")
    }
    if graph["host/Cargo.toml"] != nil || graph["host/Cargo.lock"] != nil {
      keys += ["host/Cargo.toml", "host/Cargo.lock"]
    }
    try ensureStudio(Set(keys) == Set(graph.keys), "Unknown Cargo project structure.")
    for key in keys {
      var trusted = try String(contentsOf: ref.appendingPathComponent(key), encoding: .utf8)
      if key == "Cargo.toml" || key == "Cargo.lock" {
        trusted = trusted.replacingOccurrences(
          of: "name = \"pressure-plate\"", with: "name = \"\(package)\"")
      }
      if key == "Cargo.toml" {
        trusted = trusted.replacingOccurrences(of: "../../crates/", with: "crates/")
          .replacingOccurrences(of: "[features]", with: "[features]\ndefault = [\"gb-bank\"]")
          .replacingOccurrences(
            of: "[dependencies]", with: "[dependencies]\nrgb-game = { path = \"crates/rgb-game\" }")
      }
      guard let actual = graph[key] else { throw StudioError("Missing \(key).") }
      func canonical(_ data: Data) -> [String] {
        let fields = String(decoding: data, as: UTF8.self).components(separatedBy: "[[package]]")
        return [fields[0]]
          + fields.dropFirst().map { $0.trimmingCharacters(in: .newlines) }.sorted()
      }
      try ensureStudio(
        key.hasSuffix(".lock")
          ? canonical(actual) == canonical(Data(trusted.utf8))
          : actual == Data(trusted.utf8),
        "Modified \(key). Only the supported Relay build graph can be converted.")
    }
  }
  func snapshot(writing converted: Data?, staged: Bool = false) throws -> [String: Entry] {
    let base = staged ? stage : source
    var result = [String: Entry]()
    var graph = [String: Data]()
    var total = 0
    func collect(_ key: String, _ depth: Int) throws {
      try ensureStudio(!ticket.cancelled, "Conversion cancelled.")
      try ensureStudio(
        depth < 24 && result.count < 8192 && result[key] == nil,
        "Unexpected project size, depth or duplicate path.")
      let name = key.split(separator: "/").last.map(String.init) ?? ""
      var st = stat()
      let fd = openat(base, key.isEmpty ? "." : key, flags)
      guard fd >= 0 else { throw StudioError("Missing or linked input \(key).") }
      defer { close(fd) }
      try ensureStudio(fstat(fd, &st) == 0)
      let directory = st.st_mode & S_IFMT == S_IFDIR
      try ensureStudio(
        ![".cargo", "build.rs", "rust-toolchain", "rust-toolchain.toml"].contains(name)
          && !key.hasPrefix(".rgb-copy-"), "Unknown build control or path \(key).")
      if key.hasPrefix("tools/rom/") {
        let relative = String(key.dropFirst("tools/rom/".count))
        try ensureStudio(
          directory ? ["src", "src/bin"].contains(relative) : compiler.contains(relative),
          "Unknown compiler input \(key).")
      }
      var digest: String?
      if directory {
        if converted != nil && !key.isEmpty {
          let parent = (key as NSString).deletingLastPathComponent
          let parentFD = openat(stage, parent.isEmpty ? "." : parent, flags | O_DIRECTORY)
          guard parentFD >= 0 else { throw StudioError("Missing destination parent.") }
          defer { close(parentFD) }
          try ensureStudio(mkdirat(parentFD, name, 0o700) == 0, "Cannot stage directory \(key).")
        }
        for child in try names(fd) {
          if !staged
            && (["target", ".git", "__pycache__", ".DS_Store"].contains(child)
              || (depth == 0 && child == "dist"))
          {
            continue
          }
          try collect(key.isEmpty ? child : key + "/" + child, depth + 1)
        }
      } else {
        try ensureStudio(
          st.st_mode & S_IFMT == S_IFREG && st.st_nlink == 1 && st.st_size >= 0
            && st.st_size <= 16 * 1024 * 1024, "Unsupported file or link \(key).")
        total += Int(st.st_size)
        try ensureStudio(total <= 128 * 1024 * 1024, "Project exceeds the copy limit.")
        let file = FileHandle(fileDescriptor: fd, closeOnDealloc: false)
        let bytes = try file.read(upToCount: Int(st.st_size) + 1) ?? Data()
        try ensureStudio(bytes.count == st.st_size, "Input changed during copy.")
        if !staged, let original = expected[key] {
          try ensureStudio(
            original.bytes == bytes && original.inode == st.st_ino && original.device == st.st_dev,
            "Source changed during conversion.")
        }
        if !key.hasPrefix("tools/rom/") && key != "tools/rom-tool" {
          if ["Cargo.toml", "Cargo.lock"].contains(name) { graph[key] = bytes }
          if let converted, !adopt || !kit.contains(key) {
            try write(
              key == worldFile ? converted : bytes, key, executable: st.st_mode & 0o100 != 0)
          }
        }
        digest = bytes.fingerprint
      }
      result[key] = Entry(device: st.st_dev, inode: st.st_ino, mode: st.st_mode, digest: digest)
    }
    try collect("", 0)
    try validateGraph(graph)
    for key in [
      "tools/rom/Cargo.toml", "tools/rom/Cargo.lock", "tools/rom/src/bin/inspect.rs",
      "tools/rom-tool", "src/game.rs", "src/lib.rs", worldFile,
    ] {
      try ensureStudio(result[key]?.digest != nil, "Missing Relay build input \(key).")
    }
    if adopt && !staged {
      for (key, digest) in Self.baseline {
        try ensureStudio(
          result[key]?.digest == digest, "Modified or missing \(key). Adopt the audio SDK manually."
        )
      }
      for (key, replacement) in try compilerFiles() where Self.baseline[key] == nil {
        let existing = result[key]?.digest
        let reference = replacement.fingerprint
        try ensureStudio(
          kit.contains(key) || key.hasSuffix("/audio.rs")
            ? result[key] == nil : existing == reference,
          "Unrecognized input \(key). The copy was cancelled.")
      }
    }
    if converted != nil {
      for (key, data) in try compilerFiles() {
        try write(data, key, executable: key == "tools/rom-tool")
      }
    }
    return result
  }
  func verifyCopy(_ snapshot: [String: Entry], converted: Data) throws {
    var wanted = snapshot.compactMapValues(\.digest)
    wanted[worldFile] = converted.fingerprint
    for (key, data) in try compilerFiles() { wanted[key] = data.fingerprint }
    let actual = try self.snapshot(writing: nil, staged: true)
    try ensureStudio(actual.compactMapValues(\.digest) == wanted, "The staged copy changed.")
  }
}
