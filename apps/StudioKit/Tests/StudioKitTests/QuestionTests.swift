// SPDX-License-Identifier: MIT
import XCTest

@testable import StudioKit

final class QuestionTests: XCTestCase {
  private var destination: CodexDestination {
    let key = try! JSONEncoder().encode(["owner", "workspace", "https://chatgpt.com", "Plus"])
      .fingerprint
    return CodexDestination(label: "ChatGPT · Plus", identity: key)
  }
  private var request: ReviewedRequest {
    ReviewedRequest(
      instruction: "Why?", facts: "Frame 16", attachments: ["Rule": "open"],
      image: Data([1, 2, 3]), allowed: nil)
  }

  func testScopedBody() throws {
    var r = request
    let input = try XCTUnwrap(JSONSerialization.jsonObject(with: r.body()) as? [[String: String]])
    XCTAssertEqual(
      input,
      [["type": "text", "text": r.text], ["type": "image", "url": "data:image/png;base64,AQID"]])
    XCTAssertEqual(r.references(in: "See [E1] and [E2]"), ["Rule"])
    r.attachments = [:]
    r.image = nil
    XCTAssertTrue(r.references(in: "[E1] open /bogus").isEmpty)
    XCTAssertFalse(String(decoding: try r.body(), as: UTF8.self).contains("data:image"))
    for forbidden in ["sk-abc123456789000", "/Users/example", "password = HIDDEN"] {
      r.attachments["Rule"] = forbidden
      XCTAssertThrowsError(try r.body())
    }
  }

  @MainActor
  func testCancelAndReconnect() async throws {
    let model = Conversation()
    let r = request
    model.draft = "keep"
    model.connect { self.destination }
    await model.waitForCheck()
    model.send(r) { _, _ in
      try? await Task.sleep(nanoseconds: 50_000_000)
      return "cancelled-marker"
    }
    model.cancel()
    model.send(r) { _, _ in
      XCTFail("Disconnected send")
      return ""
    }
    model.connect { self.destination }
    await model.waitForCheck()
    XCTAssertEqual(model.draft, "keep")
    XCTAssertEqual(model.reply, "")
    XCTAssertFalse(model.sending)
    model.send(r) { data, _ in
      XCTAssertFalse(String(decoding: data, as: UTF8.self).contains("marker"))
      return "new answer"
    }
    while model.sending { await Task.yield() }
    XCTAssertEqual(model.reply, "new answer")
    model.cancel()
    model.connect { throw StudioError("no login") }
    await model.waitForCheck()
    XCTAssertFalse(model.connected)
    XCTAssertEqual(model.draft, "keep")
  }

  #if DEBUG
    // No installed CLI, credentials, remote service or live model under test.
    private func withServer(_ mode: String, _ action: (CodexConnection, URL) async throws -> Void)
      async throws
    {
      let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
      try FileManager.default.createDirectory(
        at: dir, withIntermediateDirectories: false,
        attributes: [.posixPermissions: 0o700])
      defer { try? FileManager.default.removeItem(at: dir) }
      defer {
        if let s = try? String(contentsOf: dir.appendingPathComponent("errors")), !s.isEmpty {
          XCTFail(s)
        }
      }
      let server = dir.appendingPathComponent(mode)
      let script = #"""
        #!/usr/bin/python3
        import json, os, sys, time
        from pathlib import Path
        sys.stderr = open(Path(__file__).with_name("errors"),"w")
        name = Path(__file__).name
        log = Path(__file__).with_name("sent")
        assert set(os.environ).isdisjoint({"OPENAI_API_KEY", "CODEX_API_KEY","CODEX_HOME","OPENAI_BASE_URL"})
        assert sys.argv[1:3] == ["app-server","--stdio"]
        assert "Why?" not in str(sys.argv)
        assert os.path.samefile(os.getcwd(),os.environ["TMPDIR"])
        def emit(x): print(json.dumps(x),flush=True)
        for line in sys.stdin:
            request = json.loads(line)
            method, p = request["method"],request["params"]
            if method != "turn/start": assert "Why?" not in line and "Frame 16" not in line
            if method == "initialized": continue
            i = request["id"]
            if method == "initialize":
                result = {"userAgent":"rgb_studio/" + ("0.170.0" if name=="old" else "0.179.0")}
            elif method == "account/read":
                assert p == {"refreshToken":False}
                account = {"type":"chatgpt","email":"excluded@example.invalid"}
                if name == "api" or (name=="switch" and i==4): account = {"type":"apiKey"}
                if name == "out": account = None
                if account: account["planType"]="plus"
                workspace = "other" if name=="workspace" and i==4 else "workspace"
                result = dict(account=account,requiresOpenaiAuth=True,userId="other" if name=="owner" else "owner",
                              workspaceRouting=dict(chatgptAccountId=workspace,backendOrigin="https://chatgpt.com"))
            elif method == "thread/start":
                assert p["ephemeral"] and p["isolatedDynamicTools"] and p["dynamicTools"] == []
                assert p["environments"] == [] and p["approvalPolicy"] == "never" and p["modelProvider"]=="openai"
                result = dict(approvalPolicy="never",isolatedDynamicTools=name!="ambient",
                    instructionSources=["global"] if name=="instructions" else [],runtimeWorkspaceRoots=[],
                    modelProvider="custom" if name=="proxy" else "openai",cwd=p["cwd"],
                    sandbox=dict(type="readOnly",networkAccess=name=="network"),
                    thread=dict(id="new",ephemeral=True,modelProvider="openai"))
            elif method == "turn/start":
                log.write_text(line)
                assert p["threadId"] == "new" and "excluded@" not in line
                if name in ("cancel","hang","malformed","ok"):
                    import subprocess
                    proc=subprocess.Popen(["/bin/sleep","30"])
                    log.with_name("pids").write_text(f"{os.getpid()} {proc.pid}")
                if name in ("cancel","hang"): time.sleep(30)
                if name=="malformed": print("bad",flush=True); continue
                if name=="rpc":
                    emit(dict(id=12,method="item/tool/call",params={}));continue
                emit(dict(method="account/updated",params=dict(authMode=None,reason="workspaceRoutingReady")))
                emit(dict(id=i,result=dict(turn=dict(id="mine"))))
                for tid,phase,text in [("old","final_answer","wrong"),("mine","commentary","thinking"),("mine","final_answer","clear [E1]")]:
                    if name=="embedded": continue
                    item=dict(type="agentMessage",text=text,phase=None if name=="legacy" else phase)
                    emit(dict(method="item/completed",params=dict(threadId="new",turnId=tid,item=item)))
                turn = dict(id="mine",status="failed" if name=="failed" else "completed")
                if name=="embedded": turn["items"]=[dict(type="agentMessage",phase="final_answer",text="clear [E1]")]
                emit(dict(method="turn/completed",params=dict(threadId="new",turn=turn)))
                continue
            else: raise AssertionError()
            emit(dict(id=i,result=result))
        """#
      try Data(script.utf8).write(to: server)
      try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: server.path)
      try await action(
        CodexConnection(testServer: server, timeout: mode == "hang" ? 2.5 : 6),
        dir.appendingPathComponent("sent"))
      if ["cancel", "ok", "hang", "malformed"].contains(mode) {
        let ids = try String(contentsOf: dir.appendingPathComponent("pids")).split(separator: " ")
          .compactMap { Int32($0) }
        XCTAssertEqual(ids.count, 2)
        for pid in ids {
          for _ in 0..<40 where kill(pid, 0) == 0 { try await Task.sleep(nanoseconds: 25_000_000) }
          let status = kill(pid, 0)
          let code = errno
          XCTAssertEqual(status, -1, mode)
          XCTAssertEqual(code, ESRCH, mode)
        }
      }
    }

    func testHandshakeDoesNotSendAndTurnIsBoundToReviewedInput() async throws {
      try await withServer("ok") { client, log in
        let login = try await client.check()
        XCTAssertEqual(login, self.destination)
        XCTAssertFalse(FileManager.default.fileExists(atPath: log.path))
        let reply = try await client.send(request.body(), to: self.destination)
        XCTAssertEqual(reply, "clear [E1]")
        let turn = try XCTUnwrap(
          JSONSerialization.jsonObject(with: Data(contentsOf: log)) as? [String: Any])
        let params = try XCTUnwrap(turn["params"] as? [String: Any])
        XCTAssertEqual(
          params["input"] as? [[String: String]],
          try JSONSerialization.jsonObject(with: request.body()) as? [[String: String]])
      }
    }

    func testLoginAndIsolationRefusalsPrecedePayload() async throws {
      for mode in ["out", "old", "api", "switch", "ambient", "instructions", "proxy", "network"] {
        try await withServer(mode) { client, log in
          do {
            _ = try await client.send(request.body(), to: self.destination)
            XCTFail(mode)
          } catch let e as StudioError {
            XCTAssertEqual(
              e.message,
              ["out", "api", "switch"].contains(mode)
                ? CodexConnection.login : CodexConnection.incompatible, mode)
          }
          XCTAssertFalse(FileManager.default.fileExists(atPath: log.path), mode)
        }
      }
    }

    func testSameModeChangesAndUnclassifiedReplies() async throws {
      for mode in ["workspace", "owner", "legacy", "embedded"] {
        try await withServer(mode) { client, log in
          if ["legacy", "embedded"].contains(mode) {
            let reply = try await client.send(request.body(), to: self.destination)
            XCTAssertEqual(reply, "clear [E1]")
          } else {
            do {
              _ = try await client.send(request.body(), to: self.destination)
              XCTFail(mode)
            } catch let e as StudioError { XCTAssertEqual(e.message, CodexConnection.changed) }
            XCTAssertFalse(FileManager.default.fileExists(atPath: log.path))
          }
        }
      }
    }
    func testCancellationReapsBothProcesses() async throws {
      try await withServer("cancel") { client, log in
        let pids = log.deletingLastPathComponent().appendingPathComponent("pids")
        let task = Task { try await client.send(request.body(), to: self.destination) }
        for _ in 0..<200 where !FileManager.default.fileExists(atPath: pids.path) {
          try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertTrue(FileManager.default.fileExists(atPath: pids.path))
        task.cancel()
        do {
          _ = try await task.value
          XCTFail("Cancelled reply delivered")
        } catch is CancellationError {}
      }
    }
    func testNoPartialResultsOrRetries() async throws {
      for mode in ["failed", "rpc", "malformed", "hang"] {
        try await withServer(mode) { client, log in
          do {
            _ = try await client.send(request.body(), to: self.destination)
            XCTFail(mode)
          } catch let e as StudioError {
            XCTAssertFalse(e.message.contains("excluded"))
            if mode == "hang" { XCTAssertTrue(e.message.contains("timed out")) }
          }
          XCTAssertTrue(FileManager.default.fileExists(atPath: log.path), mode)
        }
      }
    }
  #endif
}

extension Conversation {
  fileprivate func waitForCheck() async {
    while checking { await Task.yield() }
  }
}
