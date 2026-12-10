"""Exercise pinned Codex + Pocket with a loopback Responses fixture, never a live credential."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from hashlib import sha256
import json
import struct
import zlib
from pathlib import Path
import sys
from threading import Thread

from live import load, require, rgb_pixels, run, verify, write


class Model(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        require(self.headers["Authorization"] == "Bearer offline-test", "unexpected credential")
        tools = {t["name"]: t for t in body["tools"] if "name" in t}
        require("shell" not in tools and "exec_command" not in tools and
                "read_memory" not in {t["name"] for t in tools["mcp__pocket"]["tools"]}, "excess access")
        state = self.server
        i = state.index
        if i:
            output = next(x["output"] for x in reversed(body["input"]) if x["type"] == "function_call_output")
            if isinstance(output, list):
                output = output[0]["text"]
            output = output.split("Output:\n")[-1]
            if not output.startswith("{"):
                print("Missing tool output at", i, flush=True)
                self.send_error(400)
                return
            data = json.loads(output)
            if i == 1:
                state.session = data["sessions"][0]["session_id"]
            if i == 2:
                state.run = data["run_id"]
            if "capture_id" in data:
                state.pin = data["capture_id"]
                state.frame = data["frame"]
        state.index += 1
        if i == len(state.script):
            answer = dict(frame=state.frame, bars_visible=state.faulty)
            item = dict(type="message", role="assistant", id="msg",
                        content=[dict(type="output_text", text=json.dumps(answer))])
        else:
            tool, args = state.script[i]
            if tool in ("get_object", "release_capture"):
                args.update(capture_id=state.pin)
            elif tool != "sessions":
                args.update(session=state.session, run=state.run)
                if tool != "replay_log":
                    args.update(request_id=f"r{i}")
            item = dict(type="function_call", namespace="mcp__pocket", name=tool, arguments=json.dumps(args),
                        call_id=f"call{i}", id=f"fc_{i}")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()

        def emit(kind, **fields):
            event = json.dumps(dict(type=kind, **fields))
            self.wfile.write(f"event: {kind}\ndata: {event}\n\n".encode())

        emit("response.created", response={"id": f"r{i}"})
        emit("response.output_item.added", item=item, output_index=0)
        emit("response.output_item.done", item=item, output_index=0)
        emit("response.completed", response=dict(id=f"r{i}", status="completed", output=[item],
                                                usage=dict(input_tokens=8, output_tokens=2, total_tokens=10)))


def script():
    yield "sessions", {}
    yield "start", {"rom": "plate"}
    for n in range(1, 17):
        if n in (6, 11, 14):
            yield "set_buttons", {"buttons": {6: 1, 11: 0, 14: 8}[n]}
        yield "step_frame", {"image": n >= 15}
        if n == 16:
            yield "get_object", {"object": "door"}
        yield "release_capture", {}
    yield "set_buttons", {"buttons": 0}
    yield "resume", {}
    yield "pause", {}
    yield "replay_log", {"from_cycle": 0}


def reject(bundle, revision, fixtures, **kwargs):
    try:
        verify(bundle, revision, fixtures, **kwargs)
    except ValueError:
        return
    raise ValueError("accepted inconsistent recording")


def mutate_pixel(bundle, revision, fixtures, report):
    path = bundle / "frame-16.png"
    obs = bundle / "frame-16.json"
    original = path.read_bytes()
    record = obs.read_bytes()
    pixels = bytearray(rgb_pixels(original))
    pixels[:3] = bytes([255 - pixels[0]]) * 3
    compressed = zlib.compress(b"".join(b"\0" + pixels[i:i+480] for i in range(0, len(pixels), 480)))
    block = b"IDAT" + compressed
    path.write_bytes(original[:33] + struct.pack(">I", len(compressed)) + block
                     + struct.pack(">I", zlib.crc32(block)) + original[-12:])
    changed = json.loads(record)
    changed["screen"]["rgb_sha256"] = sha256(pixels).hexdigest()
    write(obs, changed)
    hashes = report["files"].copy()
    for p in (path, obs):
        hashes[p.name] = sha256(p.read_bytes()).hexdigest()
    write(bundle / "manifest.json", dict(report, files=hashes))
    try:
        verify(bundle, revision, fixtures)
    except ValueError as error:
        require("outside the door" in str(error), "wrong mutation failure")
    else:
        raise ValueError("missed non-door pixel")
    path.write_bytes(original)
    obs.write_bytes(record)
    write(bundle / "manifest.json", report)


def test(binary, server, fixtures, dest, revision):
    for role, wrong in [("named", False), ("faulty", False), ("faulty", True)]:
        bundle = dest / ("wrong" if wrong else role)
        with ThreadingHTTPServer(("127.0.0.1", 0), Model) as model:
            model.index, model.run, model.faulty, model.script = 0, "idle", (role == "faulty") != wrong, list(script())
            Thread(target=model.serve_forever, daemon=True).start()
            try:
                require(run(binary, server, fixtures, bundle, revision, None,
                            stub=model.server_port, role=role) is not wrong, "unexpected offline result")
            finally:
                model.shutdown()
        manifest = bundle / "manifest.json"
        if wrong:
            report = load(manifest)
            require(report["stage"] == "diagnosis" and report["result"] == "failed"
                    and report["retention_days"] == 90 and len(report["files"]) == 5, "lost failure evidence")
            reject(bundle, revision, fixtures)
            print("Rejected a wrong diagnosis while retaining sanitized evidence.")
            continue
        report = verify(bundle, revision, fixtures)
        require(report["result"] == "offline_verified" and report["diagnosis"]["frame"] == 16,
                "wrong offline result")
        mutate_pixel(bundle, revision, fixtures, report)
        reject(bundle, revision, fixtures, mac=True)
        write(manifest, dict(report, prompt="unexpected"))
        reject(bundle, revision, fixtures)
        write(manifest, dict(report, tokens={"transcript": "unexpected"}))
        reject(bundle, revision, fixtures)
        write(manifest, report)
        reject(bundle, "0"*40, fixtures)
        for tool in ("resume", "pause", "step_frame", "get_object"):
            write(manifest, dict(report, outcomes=[r for r in report["outcomes"] if r[0] != tool]))
            reject(bundle, revision, fixtures)
        write(manifest, dict(report, diagnosis=dict(frame=16, bars_visible=role != "faulty")))
        reject(bundle, revision, fixtures)
        write(manifest, report)
        require(not any(b"offline-test" in p.read_bytes() for p in bundle.iterdir()), "credential retained")
        print(f"Verified {role} diagnosis and offline rejection controls.")


if __name__ == "__main__":
    test(*map(Path, sys.argv[1:5]), sys.argv[5])
