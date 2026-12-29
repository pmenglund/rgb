// SPDX-License-Identifier: MIT
import Foundation

// Capture the complete input tree of a supported standalone starter, including
// nested modules and build scripts. Commands execute only after project trust.
// Cargo outputs, battery saves and private editor settings never enter the copy.
struct BuildInputs {
  let files: [String: Data]
  let digest: String
  init(_ root: URL) throws {
    var values = [String: Data]()
    var total = 0
    func collect(_ path: String, _ depth: Int) throws {
      try ensureStudio(depth < 24, "Too many nested project folders.")
      let dir = path.isEmpty ? root : root.appendingPathComponent(path)
      for item in try FileManager.default.contentsOfDirectory(atPath: dir.path).sorted() {
        if depth == 0
          && ![
            ".rgb-project", "rgb.toml", "Cargo.toml", "Cargo.lock", "header.toml", "build.rs",
            "src", "assets", "tests", "tools", "crates", "reference", ".cargo",
            "rust-toolchain.toml",
          ].contains(item)
        {
          continue
        }
        if ["target", ".git", ".rgb-studio", ".DS_Store", "__pycache__"].contains(item)
          || [".sav", ".ram", ".gb", ".gbc"].contains(where: item.hasSuffix)
        {
          continue
        }
        let relative = path.isEmpty ? item : path + "/" + item
        if ["assets/cells.bin", "assets/objects.bin", "assets/audio.bin", "assets/tiles.bin"]
          .contains(relative)
        {
          continue
        }
        var st = stat()
        try ensureStudio(lstat(root.appendingPathComponent(relative).path, &st) == 0)
        if st.st_mode & S_IFMT == S_IFDIR {
          try collect(relative, depth + 1)
          continue
        }
        let data = try SourceFile.read(relative, in: root, limit: 16 * 1024 * 1024).bytes
        total += data.count
        try ensureStudio(
          total <= 64 * 1024 * 1024 && values.count < 4096, "Project too large for a Studio build.")
        values[relative] = data
      }
    }
    try collect("", 0)
    files = values
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    var hashes = values.mapValues(\.fingerprint)
    // Cargo sorts package records on the first build of a renamed starter.
    // Ignore only their order, preserving all fields and checksums.
    if let lock = values["Cargo.lock"], let text = String(data: lock, encoding: .utf8) {
      let records = text.components(separatedBy: "[[package]]")
      let canonical =
        [records[0]] + records.dropFirst().map { $0.trimmingCharacters(in: .newlines) }.sorted()
      hashes["Cargo.lock"] = try encoder.encode(canonical).fingerprint
    }
    digest = try encoder.encode(hashes).fingerprint
  }
  func stage(in dir: URL) throws {
    for (path, data) in files {
      let file = dir.appendingPathComponent(path)
      try FileManager.default.createDirectory(
        at: file.deletingLastPathComponent(), withIntermediateDirectories: true,
        attributes: [.posixPermissions: 0o700])
      try PrivateFiles.write(data, at: file)
    }
    try ensureStudio(try BuildInputs(dir).digest == digest, "Build staging failed verification.")
  }
}

final class CommandHandle: @unchecked Sendable {
  private let lock = NSLock()
  private var process: Process?
  private var stopped = false
  private var group: pid_t?
  func attach(_ p: Process) throws {
    lock.lock()
    defer { lock.unlock() }
    try ensureStudio(!stopped, "Cancelled.")
    try p.run()
    process = p
    let pid = p.processIdentifier
    if pid > 1 && getpgid(pid) == pid { group = pid }
  }
  var cancelled: Bool {
    lock.lock()
    defer { lock.unlock() }
    return stopped
  }
  func stop() {
    lock.lock()
    defer { lock.unlock() }
    stopped = true
    guard let p = process, group != nil || p.isRunning else { return }
    let pid = p.processIdentifier
    // Never signal Studio's own process group.
    let target = group.map { -$0 } ?? pid
    kill(target, SIGTERM)
    DispatchQueue.global().asyncAfter(deadline: .now() + 0.4) {
      if p.isRunning || (target < 0 && kill(target, 0) == 0) { kill(target, SIGKILL) }
    }
  }
}
