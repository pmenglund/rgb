// SPDX-License-Identifier: MIT
import Foundation

struct Run {
  static func helper(_ name: String) throws -> URL {
    let file = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/" + name)
    try ensureStudio(
      FileManager.default.isExecutableFile(atPath: file.path), "Rebuild Studio to install \(name).")
    return file
  }
  static func execute(
    _ url: URL, _ args: [String], directory: URL? = nil, input: Data? = nil,
    limit: Int = 524288, timeout: TimeInterval = 120, showErrors: Bool = false,
    handle: CommandHandle = CommandHandle()
  ) throws -> Data {
    let p = Process()
    p.executableURL = url
    p.arguments = args
    p.currentDirectoryURL = directory ?? URL(fileURLWithPath: "/")
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    p.environment = [
      "HOME": home,
      "PATH": home + "/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
      "LANG": "en_US.UTF-8", "TMPDIR": FileManager.default.temporaryDirectory.path,
    ]
    let writer = Pipe()
    let reader = Pipe()
    p.standardOutput = reader
    p.standardError = showErrors ? reader : FileHandle.nullDevice
    p.standardInput = input == nil ? FileHandle.nullDevice : writer
    if args.first == "play", let paired = try? Handoff.sibling("RGBPocket") {
      p.environment?["RGB_POCKET_APP"] = paired.path
    }
    // waitUntilExit pumps the calling run loop. A world lookup during SwiftUI
    // layout must finish before another UI update can run on that same stack.
    let finished = DispatchSemaphore(value: 0)
    p.terminationHandler = { _ in finished.signal() }
    try handle.attach(p)
    if let input {
      DispatchQueue.global().async {
        try? writer.fileHandleForWriting.write(contentsOf: input)
        try? writer.fileHandleForWriting.close()
      }
    }
    let deadline = DispatchWorkItem { handle.stop() }
    DispatchQueue.global().asyncAfter(deadline: .now() + timeout, execute: deadline)
    defer { deadline.cancel() }
    var result = Data()
    var descriptor = pollfd(
      fd: reader.fileHandleForReading.fileDescriptor, events: Int16(POLLIN | POLLHUP), revents: 0)
    var buffer = [UInt8](repeating: 0, count: 16384)
    while !handle.cancelled {
      let ready = poll(&descriptor, 1, 100)
      if ready == 0 || (ready < 0 && errno == EINTR) { continue }
      guard ready > 0 else {
        handle.stop()
        break
      }
      let n = read(descriptor.fd, &buffer, buffer.count)
      if n == 0 { break }
      if n < 0 && errno == EINTR { continue }
      guard n > 0 else {
        handle.stop()
        break
      }
      let bytes = Data(buffer.prefix(n))
      if result.count + bytes.count > limit {
        handle.stop()
        try? reader.fileHandleForReading.close()
        finished.wait()
        throw StudioError("Tool output exceeded its limit.")
      }
      result.append(bytes)
    }
    finished.wait()
    try ensureStudio(!handle.cancelled, "Command cancelled or timed out.")
    if args == RuleReport.arguments, p.terminationReason == .exit, p.terminationStatus == 1,
      RuleReport.decode(result)?.passed == false
    {
      return result
    }
    guard p.terminationStatus == 0 else {
      throw StudioError(
        showErrors && !result.isEmpty
          ? String(decoding: result.suffix(3600), as: UTF8.self)
          : "\(url.lastPathComponent) could not complete the request. No changes applied.")
    }
    return result
  }
}
