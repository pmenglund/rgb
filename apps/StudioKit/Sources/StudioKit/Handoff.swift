// SPDX-License-Identifier: MIT
import AppKit
import Foundation

enum PrivateFiles {
  static var base: URL {
    FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
      .appendingPathComponent("RGB Studio")
  }
  static func folder(_ path: String) throws -> URL {
    var url = base.deletingLastPathComponent()
    for component in ["RGB Studio"] + path.components(separatedBy: "/") {
      try ensureStudio(!["", ".", ".."].contains(component))
      url.appendPathComponent(component)
      var st = stat()
      if mkdir(url.path, 0o700) != 0 && errno != EEXIST {
        throw StudioError("Cannot prepare private storage.")
      }
      try ensureStudio(
        lstat(url.path, &st) == 0 && st.st_uid == getuid() && st.st_mode & S_IFMT == S_IFDIR
          && st.st_mode & 0o077 == 0, "Private storage must be an owner-only folder.")
    }
    return url
  }
  // Remove only expired, owner-created records with generated names. Never
  // scavenge an active transaction, even when the project no longer exists.
  static func reap(_ path: String, now: Date = Date()) {
    guard let dir = try? folder(path),
      let items = try? FileManager.default.contentsOfDirectory(
        at: dir, includingPropertiesForKeys: nil)
    else { return }
    let prefix = path == "Recovery" ? "closed-" : ""
    for url in items where url.lastPathComponent.hasPrefix(prefix) {
      var st = stat()
      guard UUID(uuidString: String(url.lastPathComponent.dropFirst(prefix.count))) != nil,
        lstat(url.path, &st) == 0, st.st_uid == getuid(),
        st.st_mode & S_IFMT == (path == "Recovery" ? S_IFDIR : S_IFREG),
        now.timeIntervalSince1970 - Double(st.st_mtimespec.tv_sec) > 120
      else { continue }
      try? FileManager.default.removeItem(at: url)
    }
  }
  static func write(_ bytes: Data, at url: URL) throws {
    let fd = open(url.path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC | O_NOFOLLOW_ANY, 0o600)
    guard fd >= 0 else { throw StudioError("Private file unavailable (\(errno)).") }
    let file = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
    try file.write(contentsOf: bytes)
    try file.synchronize()
    try file.close()
  }
  static func validDigest(_ string: String) -> Bool {
    string.utf8.count == 64
      && string.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
  }
}

struct Handoff: Codable {
  let nonce: UUID
  let created: Date
  let capture: Capture
  let selection, revision: String
  let symbol: String?
  var liveID: UUID? = nil
  #if RGB_HANDOFF_TEST
    static let namespace = "org.rgb.handofftest"
  #else
    static let namespace = "org.rgb"
  #endif
  static let event = Notification.Name(namespace + ".studio.inspect")
  // Release peers are pinned to one another by the trusted, local paired
  // installation. A bundle identifier alone does not identify an executable.
  static func verifyPeer(_ url: URL, name: String, digest: String) throws {
    let relative = "Contents/MacOS/" + name
    try ensureStudio(
      PrivateFiles.validDigest(digest)
        && Bundle(url: url)?.executableURL?.standardizedFileURL.path
          == url.appendingPathComponent(relative).standardizedFileURL.path,
      "Invalid peer bundle.")
    let binary = try SourceFile.read(relative, in: url, limit: 64 * 1024 * 1024)
    try ensureStudio(
      binary.bytes.fingerprint == digest,
      "The paired application changed. Reinstall the matching pair.")
  }
  static func sibling(_ name: String) throws -> URL {
    let url = Bundle.main.bundleURL.deletingLastPathComponent().appendingPathComponent(
      name + ".app")
    try ensureStudio(
      Bundle(url: url)?.bundleIdentifier
        == namespace + (name == "RGBStudio" ? ".studio" : ".pocket")
        && url.standardizedFileURL.path == url.resolvingSymlinksInPath().path,
      "Install RGB Studio and RGB Pocket together in the same folder.")
    guard let file = Bundle.main.url(forResource: "peer", withExtension: "sha256") else {
      throw StudioError("Install a paired release of RGB Studio and Pocket to use handoff.")
    }
    try verifyPeer(
      url, name: name,
      digest: try String(contentsOf: file, encoding: .utf8).trimmingCharacters(
        in: .whitespacesAndNewlines))
    return url
  }
  @MainActor func open() async throws {
    let destination = try Self.sibling("RGBStudio")
    PrivateFiles.reap("Handoffs")
    let folder = try PrivateFiles.folder("Handoffs")
    let url = folder.appendingPathComponent(nonce.uuidString)
    let data = try JSONEncoder().encode(self)
    try PrivateFiles.write(data, at: url)
    defer { try? FileManager.default.removeItem(at: url) }
    let options = NSWorkspace.OpenConfiguration()
    options.activates = true
    let application = try await NSWorkspace.shared.openApplication(
      at: destination, configuration: options)
    try ensureStudio(
      application.bundleURL?.standardizedFileURL.path == destination.standardizedFileURL.path)
    // Launch Services may return before Studio has installed its observer.
    // Repeat only the opaque signal. Studio atomically claims the file once.
    let digest = data.fingerprint
    for _ in 0..<25 {
      guard FileManager.default.fileExists(atPath: url.path) else { return }
      DistributedNotificationCenter.default().postNotificationName(
        Self.event, object: nonce.uuidString,
        userInfo: ["digest": digest, "sender": Int(getpid())], deliverImmediately: true)
      try await Task.sleep(nanoseconds: 200_000_000)
    }
    if FileManager.default.fileExists(atPath: url.path) {
      throw StudioError("Studio did not accept this handoff. Open the paired apps and try again.")
    }
  }
  @MainActor static func receive(_ note: Notification) throws -> Handoff {
    guard let sender = note.userInfo?["sender"] as? Int32,
      let who = NSRunningApplication(processIdentifier: sender),
      let text = note.object as? String, let nonce = UUID(uuidString: text),
      let digest = note.userInfo?["digest"] as? String
    else { throw StudioError("Invalid handoff.") }
    let trusted = try sibling("RGBPocket")
    try ensureStudio(who.bundleURL?.standardizedFileURL.path == trusted.standardizedFileURL.path)
    PrivateFiles.reap("Handoffs")
    let folder = try PrivateFiles.folder("Handoffs")
    let claim = UUID().uuidString
    let file = folder.appendingPathComponent(claim)
    try FileManager.default.moveItem(at: folder.appendingPathComponent(nonce.uuidString), to: file)
    defer { try? FileManager.default.removeItem(at: file) }
    let data = try SourceFile.read(claim, in: folder, limit: 262144).bytes
    try ensureStudio(data.fingerprint == digest)
    let handoff = try JSONDecoder().decode(Self.self, from: data)
    try ensureStudio(
      handoff.nonce == nonce && abs(handoff.created.timeIntervalSinceNow) < 60
        && PrivateFiles.validDigest(handoff.capture.state.rom) && handoff.capture.image != nil)
    return handoff
  }
}
