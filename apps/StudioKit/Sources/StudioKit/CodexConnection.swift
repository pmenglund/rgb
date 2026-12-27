// SPDX-License-Identifier: MIT
import Darwin
import Foundation

// Only a display label and an in-memory digest leave the authentication step.
struct CodexDestination: Sendable, Equatable {
  let label: String
  let identity: String
}

// One local App Server per request. The experimental startup contract is pinned,
// and its effective values are checked before any reviewed material is written.
struct CodexConnection: Sendable {
  static let version = "0.179.0"
  static let unavailable =
    "Install Codex CLI \(version) and sign in with ChatGPT, then check again."
  static let incompatible =
    "Codex could not confirm an isolated session. Check Codex CLI \(version)."
  static let login = "Sign in to Codex with ChatGPT, then reconnect. RGB cannot use API keys."
  static let incomplete =
    "Codex did not return a complete answer. Review the draft before retrying."
  private let executable: URL?
  private let timeout: TimeInterval

  init() {
    // Never search a game directory, the shell PATH or a project preference.
    executable = [
      "/opt/homebrew/bin/codex", "/usr/local/bin/codex",
      "/Applications/Codex.app/Contents/Resources/codex",
    ]
    .first(where: FileManager.default.isExecutableFile(atPath:))
    .map { URL(fileURLWithPath: $0).resolvingSymlinksInPath() }
    timeout = 100
  }

  #if DEBUG
    init(testServer: URL, timeout: TimeInterval = 5) {
      executable = testServer
      self.timeout = timeout
    }
  #endif

  static let changed =
    "Your Codex account or workspace changed. Reconnect and review the destination."
  func check() async throws -> CodexDestination { try await run(nil, nil).0 }
  func send(_ input: Data, to reviewed: CodexDestination) async throws -> String {
    try await run(input, reviewed).1
  }

  private func run(_ input: Data?, _ reviewed: CodexDestination?) async throws -> (
    CodexDestination, String
  ) {
    guard let executable else { throw StudioError(Self.unavailable) }
    let worker = Task.detached(priority: .userInitiated) {
      let files = FileManager.default
      let dir = files.temporaryDirectory.resolvingSymlinksInPath()
        .appendingPathComponent(UUID().uuidString, isDirectory: true)
      try files.createDirectory(
        at: dir, withIntermediateDirectories: false,
        attributes: [.posixPermissions: 0o700])
      defer { try? files.removeItem(at: dir) }
      let server = CodexServer(directory: dir, timeout: input == nil ? min(timeout, 20) : timeout)
      defer { server.close() }
      try server.start(executable)
      return try server.exchange(input, reviewed)
    }
    return try await withTaskCancellationHandler {
      try await worker.value
    } onCancel: {
      worker.cancel()
    }
  }
}

// Confined to one detached task. Polling both ends also bounds a hung startup,
// a server that stops reading a large attachment and a never-terminated line.
private final class CodexServer {
  typealias Object = [String: Any]
  private let directory: URL
  private let deadline: TimeInterval
  private let child = Process()
  private var processGroup: pid_t?
  private var earlyItems = [Object]()
  private let input = Pipe()
  private let output = Pipe()
  private var buffer = Data()
  private var remaining = 4 * 1024 * 1024
  private let invalid = StudioError(CodexConnection.incomplete)
  private let isolation = StudioError(CodexConnection.incompatible)

  init(directory: URL, timeout: TimeInterval) {
    self.directory = directory
    deadline = ProcessInfo.processInfo.systemUptime + timeout
  }

  func start(_ executable: URL) throws {
    try Task.checkCancellation()
    child.executableURL = executable
    child.currentDirectoryURL = directory
    child.environment = [
      "HOME": FileManager.default.homeDirectoryForCurrentUser.path,
      "TMPDIR": directory.path, "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
    ]
    let settings = [
      "model_provider=\"openai\"", "chatgpt_base_url=\"https://chatgpt.com/backend-api/\"",
      "web_search=\"disabled\"", "history.persistence=\"none\"", "project_doc_max_bytes=0",
      "features.hooks=false", "features.plugins=false", "features.apps=false",
      "features.memories=false", "features.shell_tool=false", "features.shell_snapshot=false",
      "analytics.enabled=false", "otel.log_user_prompt=false", "otel.exporter=\"none\"",
      "otel.trace_exporter=\"none\"", "feedback.enabled=false",
    ]
    child.arguments =
      ["app-server", "--stdio", "--log-dir", directory.path]
      + settings.flatMap { ["-c", $0] }
    child.standardInput = input
    child.standardOutput = output
    child.standardError = FileHandle.nullDevice
    let writer = input.fileHandleForWriting.fileDescriptor
    guard fcntl(writer, F_SETNOSIGPIPE, 1) == 0, fcntl(writer, F_SETFL, O_NONBLOCK) == 0
    else { throw isolation }
    do { try child.run() } catch { throw StudioError(CodexConnection.unavailable) }
    // Verify Foundation actually gave this process its own group before authentication.
    let pid = child.processIdentifier
    guard pid > 1, getpgid(pid) == pid else { throw isolation }
    processGroup = pid
  }

  func close() {
    try? input.fileHandleForWriting.close()
    try? output.fileHandleForReading.close()
    guard processGroup != nil || child.isRunning else { return }
    let target = processGroup.map { -$0 } ?? child.processIdentifier
    kill(target, SIGTERM)
    for _ in 0..<20 where child.isRunning { usleep(10_000) }
    if child.isRunning || (target < 0 && kill(target, 0) == 0) { kill(target, SIGKILL) }
    child.waitUntilExit()
  }

  private func check() throws {
    try Task.checkCancellation()
    try ensureStudio(
      ProcessInfo.processInfo.systemUptime < deadline,
      "Codex timed out. Your draft is still here. Send again when ready.")
  }

  private func wait(_ fd: Int32, for event: Int32) throws {
    var stream = pollfd(fd: fd, events: Int16(event), revents: 0)
    while true {
      try check()
      let result = poll(&stream, 1, 75)
      if result > 0 {
        guard stream.revents & Int16(event) != 0 else { throw invalid }
        return
      }
      if result < 0 && errno != EINTR { throw invalid }
    }
  }

  private func write(_ object: Object) throws {
    let bytes = try JSONSerialization.data(withJSONObject: object) + Data([10])
    let fd = input.fileHandleForWriting.fileDescriptor
    try bytes.withUnsafeBytes { raw in
      var offset = 0
      while offset < raw.count {
        try wait(fd, for: POLLOUT)
        try check()
        let n = Darwin.write(fd, raw.baseAddress!.advanced(by: offset), raw.count - offset)
        if n < 0 && (errno == EINTR || errno == EAGAIN) { continue }
        guard n > 0 else { throw invalid }
        offset += n
      }
    }
  }

  private func read() throws -> Object {
    try check()
    let fd = output.fileHandleForReading.fileDescriptor
    var bytes = [UInt8](repeating: 0, count: 16384)
    while !buffer.contains(10) {
      try wait(fd, for: POLLIN)
      let n = Darwin.read(fd, &bytes, bytes.count)
      if n < 0 && errno == EINTR { continue }
      guard n > 0, n <= remaining, buffer.count < 1_048_576 else { throw invalid }
      remaining -= n
      buffer.append(contentsOf: bytes.prefix(n))
    }
    guard let newline = buffer.firstIndex(of: 10),
      let event = try? JSONSerialization.jsonObject(with: buffer[..<newline]) as? Object
    else { throw invalid }
    buffer.removeSubrange(...newline)
    // Never answer a server-initiated tool, permission, auth or approval request.
    if let method = event["method"] as? String {
      guard event["id"] == nil, method != "error" else { throw invalid }
      if method == "account/updated" {
        let params = event["params"] as? Object
        let mode = params?["authMode"] as? String
        let routingOnly = mode == nil && params?["reason"] as? String == "workspaceRoutingReady"
        guard mode == "chatgpt" || routingOnly else { throw StudioError(CodexConnection.login) }
      }
    }
    return event
  }

  private func call(_ id: Int, _ method: String, _ params: Object) throws -> Object {
    try write(["method": method, "id": id, "params": params])
    while true {
      let event = try read()
      if let name = event["method"] as? String {
        if method == "turn/start", name == "item/completed" || name == "turn/completed" {
          guard earlyItems.count < 32 else { throw invalid }
          earlyItems.append(event)
        }
        continue
      }
      guard event["id"] as? Int == id, event["error"] == nil,
        let result = event["result"] as? Object
      else { throw method == "thread/start" ? isolation : invalid }
      return result
    }
  }

  private func account(_ id: Int) throws -> CodexDestination {
    let result = try call(id, "account/read", ["refreshToken": false])
    guard let account = result["account"] as? Object, account["type"] as? String == "chatgpt",
      result["requiresOpenaiAuth"] as? Bool == true
    else { throw StudioError(CodexConnection.login) }
    guard let owner = result["userId"] as? String, !owner.isEmpty,
      let routing = result["workspaceRouting"] as? Object,
      let workspace = routing["chatgptAccountId"] as? String, !workspace.isEmpty,
      let origin = routing["backendOrigin"] as? String,
      [
        "https://chatgpt.com", "https://chatgpt.com/backend-api",
        "https://chatgpt.com/backend-api/",
      ].contains(origin)
    else { throw isolation }
    let plan = (account["planType"] as? String ?? "ChatGPT").capitalized
    let label = account["workspaceName"] as? String ?? plan
    let identity = try JSONEncoder().encode([owner, workspace, origin, plan]).fingerprint
    return CodexDestination(label: "ChatGPT · \(label)", identity: identity)
  }

  func exchange(_ payload: Data?, _ reviewed: CodexDestination?) throws -> (
    CodexDestination, String
  ) {
    let info = try call(
      1, "initialize",
      [
        "clientInfo": ["name": "rgb_studio", "title": "RGB Studio", "version": "1.0.0"],
        "capabilities": ["experimentalApi": true],
      ])
    guard let agent = info["userAgent"] as? String,
      agent.split(separator: " ").first?.split(separator: "/").last
        == Substring(CodexConnection.version)
    else { throw isolation }
    try write(["method": "initialized", "params": Object()])
    let destination = try account(2)
    if let reviewed, reviewed != destination { throw StudioError(CodexConnection.changed) }
    let thread = try call(
      3, "thread/start",
      [
        "cwd": directory.path, "modelProvider": "openai", "allowProviderModelFallback": false,
        "ephemeral": true, "approvalPolicy": "never", "sandbox": "read-only",
        "dynamicTools": [], "isolatedDynamicTools": true, "environments": [],
        "runtimeWorkspaceRoots": [],
        "baseInstructions": ReviewedRequest.boundary,
        "developerInstructions": ReviewedRequest.role,
      ])
    guard thread["isolatedDynamicTools"] as? Bool == true,
      thread["modelProvider"] as? String == "openai",
      thread["approvalPolicy"] as? String == "never",
      thread["cwd"] as? String == directory.path, thread["instructionSources"] as? [String] == [],
      thread["runtimeWorkspaceRoots"] as? [String] == [],
      let sandbox = thread["sandbox"] as? Object, sandbox["type"] as? String == "readOnly",
      sandbox["networkAccess"] as? Bool == false,
      let context = thread["thread"] as? Object, context["ephemeral"] as? Bool == true,
      context["modelProvider"] as? String == "openai", let id = context["id"] as? String,
      !id.isEmpty
    else { throw isolation }
    guard let payload else { return (destination, "") }
    guard reviewed == destination, try account(4) == destination else {
      throw StudioError(CodexConnection.changed)
    }
    guard let reviewed = try JSONSerialization.jsonObject(with: payload) as? [Object] else {
      throw invalid
    }
    let started = try call(
      5, "turn/start",
      [
        "threadId": id, "input": reviewed, "environments": [], "additionalContext": Object(),
        "runtimeWorkspaceRoots": [], "approvalPolicy": "never",
      ])
    guard let turn = (started["turn"] as? Object)?["id"] as? String, !turn.isEmpty else {
      throw invalid
    }
    return (destination, try answer(thread: id, turn: turn))
  }

  private func answer(thread: String, turn: String) throws -> String {
    var final: String?
    var unclassified: String?
    func collect(_ item: Object) throws {
      guard let kind = item["type"] as? String else { throw invalid }
      if ["userMessage", "reasoning"].contains(kind) { return }
      guard kind == "agentMessage" else { throw invalid }
      let phase = item["phase"] as? String
      if phase == "commentary" || phase == "partial_answer" { return }
      guard let text = item["text"] as? String, text.utf8.count <= 32768,
        !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
      else { throw invalid }
      if phase == nil {
        // Some providers leave both the preamble and terminal answer unclassified.
        unclassified = text
      } else {
        guard phase == "final_answer", final == nil || final == text else { throw invalid }
        final = text
      }
    }
    while true {
      let event = try earlyItems.isEmpty ? read() : earlyItems.removeFirst()
      guard let method = event["method"] as? String, let params = event["params"] as? Object
      else { throw invalid }
      guard params["threadId"] as? String == thread else { continue }
      if method == "turn/completed" {
        guard let result = params["turn"] as? Object, result["id"] as? String == turn,
          result["status"] as? String == "completed"
        else { throw invalid }
        for item in result["items"] as? [Object] ?? [] { try collect(item) }
        guard let answer = final ?? unclassified else { throw invalid }
        return answer
      }
      guard method == "item/completed", params["turnId"] as? String == turn else { continue }
      guard let item = params["item"] as? Object else { throw invalid }
      try collect(item)
    }
  }
}
