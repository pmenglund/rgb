"""Exercise the real newline-delimited MCP server and separate console host."""
import base64
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import select
import socket
import stat
import subprocess
import sys
import tempfile
from threading import Barrier
import time

NAMES = set("sessions history capture screen read_memory list_objects get_object release_capture replay_log start set_buttons pause step_frame resume".split())
SECRETS = []
COUNTS = {}
OUTCOMES = []


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def send(proc, data):
    proc.stdin.write(json.dumps(data).encode() + b"\n")
    proc.stdin.flush()


def read(proc):
    if not select.select([proc.stdout], [], [], 10)[0]:
        raise TimeoutError("server did not reply")
    line = proc.stdout.readline()
    require(line and not any(s in line for s in SECRETS), "missing response or credential disclosure")
    return json.loads(line)


def launch(*args):
    return subprocess.Popen([BINARY, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def close(proc):
    proc.stdin.close()
    try:
        code = proc.wait(timeout=6)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
        raise
    err = proc.stderr.read()
    require(not any(s in err for s in SECRETS), "credential in stderr")
    require(code == 0, f"server failed with exit {code}")


class Client:
    def __init__(self, proc):
        self.proc = proc
        self.seq = 0
        init = self.rpc("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                                      "clientInfo": {"name": "rgb-script", "version": "1"}})
        require("tools" in init["capabilities"], "missing MCP tools capability")
        send(proc, {"jsonrpc": "2.0", "method": "notifications/initialized"})
        listing = self.rpc("tools/list", {})["tools"]
        require({t["name"] for t in listing} == NAMES and len(listing) == len(NAMES), "tool list differs")
        info = self.info()
        self.session = info["session_id"]
        self.run = (info["status"] or {}).get("run_id", "idle")

    def rpc(self, method, params):
        self.seq += 1
        send(self.proc, {"jsonrpc": "2.0", "id": self.seq, "method": method, "params": params})
        reply = read(self.proc)
        require(reply.get("id") == self.seq and reply["jsonrpc"] == "2.0" and "result" in reply, "invalid JSON-RPC response")
        return reply["result"]

    def tool(self, name, error=None, **args):
        reply = self.rpc("tools/call", {"name": name, "arguments": args})
        data = reply["structuredContent"]
        require(json.loads(reply["content"][0]["text"]) == data, "text and structured results differ")
        if error:
            require(reply["isError"] and data["reason"] == error, f"{name} expected {error}, received {data.get('reason')}")
        else:
            require(not reply["isError"], f"{name} failed with {data.get('reason')}")
        if name in NAMES:
            COUNTS[name] = COUNTS.get(name, 0) + 1
            OUTCOMES.append([name, error or "ok"])
        if not error and (name == "screen" or args.get("image")):
            image = reply["content"][1]
            require(image["type"] == "image" and image["mimeType"] == "image/png", "no image block")
            png = base64.b64decode(image["data"], validate=True)
            require(png.startswith(b"\x89PNG\r\n\x1a\n"), "not PNG")
            data["_png"] = png
        return data

    def info(self):
        return self.tool("sessions")["sessions"][0]

    def command(self, name, **args):
        args.setdefault("session", self.session)
        args.setdefault("run", self.run)
        if name in {"start", "set_buttons", "step_frame", "pause", "resume"}:
            args.setdefault("request_id", f"r{self.seq}")
        return self.tool(name, **args)

    def start(self, game):
        data = self.command("start", rom=game)
        self.run = data["run_id"]
        require(not data["running"] and data["frame"] == data["buttons"] == data["cycle"] == 0, "start state")

    def release(self, cap):
        self.tool("release_capture", capture_id=cap["capture_id"])


@contextmanager
def client(*args):
    proc = launch(*args)
    try:
        yield Client(proc)
    finally:
        close(proc)


def config(tmp, name, control=True, start=None, history_seconds=10):
    path = tmp / name
    games = [{"id": "plate", "rom": str(FIXTURES / "pressure-plate.gb")},
             {"id": "lantern", "rom": str(FIXTURES / "lantern-room.gb")}]
    for role in ("named", "faulty"):
        prefix = FIXTURES / "inspection" / role
        games.append({"id": role, "rom": str(prefix.with_suffix(".gb")),
                      "descriptor": str(prefix.with_suffix(".inspect.json"))})
    path.write_text(json.dumps(dict(project="demo", roms=games, control=control, start=start,
                                    history_seconds=history_seconds)))
    return path


def ordinary(config):
    with client("--headless", config) as c:
        for op in ("read_host_memory", "shell", "write_memory"):
            c.tool(op, error="unknown_tool")
        c.command("start", rom="/tmp/other.gb", error="unknown_rom")
        c.command("start", rom="plate", path="/tmp/other.gb", error="invalid_arguments")
        c.start("plate")
        c.command("start", rom="plate", run="idle", error="invalid_transition")
        c.command("capture", error="not_ready")
        c.command("step_frame", run="wrong", error="stale_run")
        initial = c.info()["status"]
        wrong = c.command("step_frame", session="wrong", error="wrong_session")
        malformed = c.command("set_buttons", session="wrong", buttons=256, error="invalid_arguments")
        missing = c.tool("history", run=c.run, error="invalid_arguments")
        require(all("status" not in reply for reply in (wrong, malformed, missing)),
                "invalid session exposed the current run")
        bad = c.command("set_buttons", buttons=256, error="invalid_arguments")
        require(bad["operation"] == "set_buttons" and bad.get("status") == initial,
                "rejected input omitted or changed the current run")
        c.command("set_buttons", buttons=1)
        a = c.command("step_frame", request_id="unique", image=True)
        b = c.command("step_frame", request_id="unique")
        require(a["capture_id"] == b["capture_id"] and b["frame"] == 1, "lost reply advanced twice")
        pin = a["capture_id"]
        require(a["machine"]["buttons"] == 1 and a["game"]["reason"] == "missing_descriptor", "ordinary input")
        require(c.tool("screen", capture_id=pin)["_png"] == a["_png"], "pin image changed")
        require(c.tool("read_memory", capture_id=pin, address=256, length=32)["bytes"] ==
                list((FIXTURES / "pressure-plate.gb").read_bytes()[256:288]), "mapped ROM differs")
        current = c.info()["status"]
        for op, args in [("list_objects", {}), ("get_object", {"object": "player"})]:
            failure = c.tool(op, capture_id=pin, error="missing_descriptor", **args)
            require(failure["operation"] == op and failure.get("status") == current,
                    "unavailable game objects omitted the current run")
        for address, length, error in [(0, 0, "invalid_arguments"), (65536, 1, "invalid_arguments"),
                                       (65535, 2, "invalid_range"), (40960, 1, "memory_unavailable"),
                                       (0, 4097, "invalid_arguments"), (-1, 1, "invalid_arguments")]:
            failure = c.tool("read_memory", capture_id=pin, address=address, length=length, error=error)
            require(failure.get("status") == current, "failed memory read omitted or changed the run")
        c.release(a)
        c.tool("screen", capture_id=pin, error="capture_expired")
        c.command("set_buttons", buttons=0)
        timeout = dict(request_id="timeout", budget=4000, error="no_completed_frame")
        stopped = c.command("step_frame", **timeout)
        require(stopped["status"] == c.info()["status"] and stopped["status"]["frame"] == 1
                and stopped["elapsed_cycles"] == stopped["status"]["cycle"] - current["cycle"] == 4000,
                "timeout lost its stopping point")
        c.release(c.command("step_frame"))
        advanced = c.info()["status"]
        require(advanced["frame"] == 2 and advanced["cycle"] > stopped["status"]["cycle"],
                "step did not resume from the timeout")
        require(c.command("step_frame", **timeout) == stopped and c.info()["status"] == advanced,
                "retry changed the timeout receipt or advanced the machine")
        c.command("resume")
        c.command("step_frame", error="invalid_transition")
        c.command("pause")
        require(not c.info()["status"]["running"], "pause failed")
    with client("--headless", config) as c:
        c.start("lantern")
        c.command("step_frame")
        # The server must exit even if its stdout pipe fills with unread results.
        for i in range(8):
            send(c.proc, {"jsonrpc": "2.0", "id": 80+i, "method": "tools/list"})
    proc = launch("--headless", config)
    stdout, _ = proc.communicate(b" " * 16384 + b"\n", timeout=6)
    require(not stdout, "accepted oversized message")


def latest_only(config):
    with client("--headless", config) as c:
        c.start("plate")
        pins = [c.command("step_frame") for _ in range(8)]
        history = c.command("history", first=1, last=8)
        require(history["lost"] and history["earliest"] == history["latest"] == 8 and
                [item["frame"] for item in history["frames"]] == [8], "incorrect eviction bounds")
        miss = c.command("capture", frame=1, error="frame_evicted")
        require(miss["earliest"] == miss["latest"] == 8, "missing eviction range")
        before = c.info()["status"]
        c.command("step_frame", error="pin_limit")
        require(c.info()["status"] == before, "pin limit advanced the machine")
        require(c.tool("screen", capture_id=pins[0]["capture_id"])["frame"] == 1, "pin lost on eviction")
        c.release(pins[0])
        require(c.command("step_frame")["frame"] == 9, "release did not restore capacity")


def inspect(config, game, observe):
    with client("--headless", config) as c:
        c.start(game)
        trace = []
        checkpoints = []
        bundle = OUT / game
        if observe:
            bundle.mkdir()
        for n in range(1, 21):
            mask = 1 if 6 <= n <= 10 else 8 if 14 <= n <= 18 else 0
            c.command("set_buttons", buttons=mask)
            a = c.command("step_frame", image=observe)
            if observe:
                # Build the replay directly from stdio, with no local memory dump.
                image = f"frame-{n}.png"
                filename = f"frame-{n}.json"
                (bundle / image).write_bytes(a.pop("_png"))
                a["screen"]["png"] = image
                (bundle / filename).write_text(json.dumps(a, indent=2) + "\n")
                checkpoints.append(dict(frame=n, cycle=a["cycle"], observation=filename))
            trace.append((a["frame"], a["cycle"], a["machine"], a["game"], a["screen"]["rgb_sha256"]))
            if observe and n >= 2:
                pin = a["capture_id"]
                c.tool("list_objects", capture_id=pin)
                c.tool("get_object", capture_id=pin, object="unknown", error="unknown_object")
                door = c.tool("get_object", capture_id=pin, object="door")
                require(door["fields"]["open"]["value"] == (n >= 16), "wrong transition frame")
                c.tool("read_memory", capture_id=pin, address=0xc008, length=11)
            c.release(a)
        if observe:
            history = c.command("history", first=15, last=16, fields=["door.open", "player.y"])
            require([r["fields"]["door.open"]["value"] for r in history["frames"]] == [False, True], "history")
            a = c.command("capture", frame=16, image=True)
            expected = "control" if game == "named" else "skipped-redraw"
            (OUT / f"{expected}.png").write_bytes(a["_png"])
            require(a["game"]["objects"]["player"]["x"]["value"] == 7 and
                    a["game"]["objects"]["player"]["y"]["value"] == 9, "player missed switch")
            require(a["screen"]["rgb_sha256"] == trace[15][-1], "history changed")
            c.release(a)
            log = c.command("replay_log", from_cycle=0)
            require(log["run_id"] == c.run and log["last_cycle"] == log["inputs"][-1]["cycle"], "replay identity")
            replay = dict(**log["profile"], inputs=log["inputs"], checkpoints=checkpoints,
                          initial_state_sha256=log["initial_state_sha256"])
            (bundle / "replay.json").write_text(json.dumps(replay, indent=2) + "\n")
            inputs = c.command("replay_log", from_cycle=0, limit=2)
            require([x["buttons"] for x in inputs["inputs"]] == [0, 1], "input log")
        return trace


def rejected(*args):
    proc = launch(*args)
    stdout, stderr = proc.communicate(timeout=6)
    require(proc.returncode != 0 and not stdout and not any(s in stderr for s in SECRETS), "unauthorized admission")


def peer(directory):
    sock = socket.socket(socket.AF_UNIX)
    sock.settimeout(3)
    sock.connect(str(directory / "socket"))
    return sock


def race(directory):
    invite = (directory / "controller").read_bytes()
    SECRETS.append(json.loads(invite)["secret"].encode())
    with peer(directory) as first, peer(directory) as second:
        gate = Barrier(2, timeout=3)
        def compete(sock):
            gate.wait()
            sock.sendall(invite)
            with sock.makefile("rb") as reader:
                return reader.readline()
        with ThreadPoolExecutor(max_workers=2) as pool:
            replies = list(pool.map(compete, (first, second)))
        require(sum(bool(r) for r in replies) == 1, "controller invitation admitted multiple clients")
        require(json.loads(max(replies, key=len)) == json.loads(invite)["session"], "wrong session")


def stalled_reader(directory, driver):
    with peer(directory) as sock:
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1024)
        sock.sendall((directory / "observer").read_bytes())
        with sock.makefile("rb") as reader:
            require(json.loads(reader.readline()) == driver.session, "wrong observer session")
            capture = dict(name="capture", arguments=dict(session=driver.session, run=driver.run))
            sock.sendall(json.dumps(capture).encode() + b"\n")
            pin = json.loads(reader.readline())["data"]["capture_id"]
            request = dict(name="read_memory", arguments=dict(capture_id=pin, address=0, length=4096))
            sock.sendall((json.dumps(request).encode() + b"\n") * 4)
            before = driver.info()["status"]["frame"]
            deadline = time.monotonic() + 3
            while driver.info()["status"]["frame"] <= before:
                require(time.monotonic() < deadline, "observer stalled gameplay")
                time.sleep(.01)


def attachment(tmp, config):
    too_long = tmp / ("x" * 120)
    rejected("--local-host", config, too_long)
    require(not too_long.exists(), "failed socket setup leaked a directory")
    directory = tmp / "owner"
    proc = launch("--local-host", config, directory)
    def owner(action):
        send(proc, action)
        return read(proc)
    def await_loss():
        deadline = time.monotonic()+3
        while owner("status")["grant"]:
            require(time.monotonic() < deadline, "disconnected controller still active")
            time.sleep(.01)
    try:
        require(proc.stdout.readline() == b"ready\n", "console host did not start")
        for path, mode in [(directory, 0o700), (directory / "socket", 0o600), (directory / "observer", 0o600)]:
            require(stat.S_IMODE(path.stat().st_mode) == mode, "unsafe permissions")
        SECRETS.append(json.loads((directory / "observer").read_text())["secret"].encode())
        rejected("--control", directory)
        with client("--observe", directory) as observer:
            for action in ("pause", "resume", "start", "set_buttons", "step_frame"):
                denied = observer.command(action, error="forbidden")
                require("status" not in denied, "forbidden control exposed the current run")
            initial = observer.info()["status"]
            require(initial["cycle"] == 0, "observer mutated state")
            owner("grant")
            race(directory)
            await_loss()
            owner("grant")
            invite = (directory / "controller").read_bytes()
            SECRETS.append(json.loads(invite)["secret"].encode())
            with client("--control", directory) as driver:
                rejected("--control", directory)
                driver.command("set_buttons", buttons=1)
                a = driver.command("step_frame", request_id="lost")
                b = observer.command("capture", frame=1)
                require(a["machine"] == b["machine"], "attached frames differ")
                expired = observer.tool("screen", capture_id=a["capture_id"], error="capture_expired")
                require(expired.get("status") == observer.info()["status"], "attached error omitted run state")
                driver.command("resume")
                stalled_reader(directory, driver)
                require(driver.info()["status"]["running"], "observer loss paused execution")
                state = owner("reclaim")["status"]
                require(not state["running"] and state["queued"] == state["buttons"] == 0, "revoke did not release")
                driver.tool("sessions", error="closed")
            with socket.socket(socket.AF_UNIX) as sock:
                sock.settimeout(2)
                sock.connect(str(directory / "socket"))
                sock.sendall(invite)
                require(not sock.recv(1), "old invitation still works")
            owner("grant")
            with client("--control", directory) as driver:
                driver.command("step_frame", request_id="lost", error="duplicate_request")
                driver.command("set_buttons", buttons=2, request_id="second-hold")
                driver.command("resume", request_id="second-run")
            await_loss()
            state = owner("reclaim")["status"]
            require(not state["running"] and state["buttons"] == state["queued"] == 0, "controller loss")
            owner("reset")
            observer.command("capture", error="stale_run")
            observer.tool("screen", capture_id=b["capture_id"], error="capture_expired")
        send(proc, "quit")
    finally:
        close(proc)
    require(not directory.exists(), "stale socket or invitation")


def cross_door(driver, first, last, stepped):
    for n in range(first, last + 1):
        if 6 <= n <= 10 or 30 <= n <= 34 or 38 <= n <= 42 or 46 <= n <= 50:
            mask = 1
        elif 14 <= n <= 18:
            mask = 8
        elif 22 <= n <= 26:
            mask = 4
        else:
            mask = 0
        driver.command("set_buttons", buttons=mask, request_id=f"pad-{n}")
        pin = driver.command("step_frame", image=n in (15, 16), request_id=f"step-{n}")
        require(pin["frame"] == n and pin["machine"]["buttons"] == mask, f"wrong step at {n}")
        if n in (15, 16):
            stepped[n] = pin
        driver.release(pin)


def check_crossing(reader, stepped, running=False):
    page = reader.command("history", first=2, last=53, limit=52,
                          fields=["door.open", "player.x", "player.y"])
    rows = page["frames"]
    require(not page["lost"] and [r["frame"] for r in rows] == list(range(2, 54))
            and all(r["available"] for r in rows), "incomplete doorway history")
    require([r["frame"] for r in rows if r["fields"]["door.open"]["value"]] == list(range(16, 54)),
            "wrong latch interval")
    require([rows[-1]["fields"][k]["value"] for k in ("player.x", "player.y")] == [10, 8],
            "player did not cross the doorway")
    if running:
        # Let at least one more picture complete between the history page
        # and the new pins, even on a fast local connection.
        deadline = time.monotonic() + 3
        while True:
            state = reader.info()["status"]
            require(state["running"], "console paused during history read")
            if state["frame"] > page["latest"]:
                break
            require(time.monotonic() < deadline, "history stalled play")
            time.sleep(.01)
    for n in (15, 16):
        old = reader.command("capture", frame=n, image=True)
        expected = stepped[n]
        require(old["capture_id"] != expected["capture_id"] and
                all(old[k] == expected[k] for k in expected if k != "capture_id"),
                f"retrospective observation differs at {n}")
        reader.release(old)


def running_history(host, directory, stepped):
    host.stdin.write("grant\n")
    host.stdin.flush()
    require(host.stdout.readline().strip() == "16 0 false false", "second grant failed")
    with client("--control", directory) as driver, client("--observe", directory) as observer:
        cross_door(driver, 17, 53, stepped)
        inputs = driver.command("replay_log", from_cycle=0)["inputs"]
        driver.command("resume", request_id="after-crossing")
        require(observer.info()["status"]["running"], "console paused before history read")
        check_crossing(observer, stepped, running=True)
        host.stdin.write("status\n")
        host.stdin.flush()
        display = host.stdout.readline().split()
        require(display[1:] == ["0", "false", "true"] and int(display[0]) > 53,
                "console did not display continued play")
        require(observer.info()["status"]["running"], "console paused after history read")
        require(driver.command("replay_log", from_cycle=0)["inputs"] == inputs,
                "history changed automated input")
        paused = driver.command("pause", request_id="finish-crossing")
        stepped[53] = observer.command("capture", frame=53, image=True)
        observer.release(stepped[53])
        return paused["frame"], inputs


def check_export(bundle, stepped, inputs):
    expected = {"replay.json"} | {f"frame-{n}.{ext}" for n in stepped for ext in ("png", "json")}
    require({p.name for p in bundle.iterdir()} == expected, "unexpected export contents")
    require(all(not p.stat().st_mode & 0o077 for p in [bundle, *bundle.iterdir()]),
            "export is not private")
    replay = json.loads((bundle / "replay.json").read_bytes())
    require(replay["inputs"] == inputs and [p["frame"] for p in replay["checkpoints"]] == [15, 16, 53],
            "wrong export timeline")
    for n, capture in stepped.items():
        record = json.loads((bundle / f"frame-{n}.json").read_bytes())
        png = record["screen"].pop("png")
        require(png == f"frame-{n}.png" and (bundle / png).read_bytes() == capture["_png"],
                f"exported picture differs at {n}")
        require({k: v for k, v in record.items() if k != "capture_id"} ==
                {k: v for k, v in capture.items() if k not in ("capture_id", "_png")},
                f"exported state differs at {n}")


def console_latest(executable):
    rom = FIXTURES / "inspection/named.gb"
    with subprocess.Popen([executable, "latest", rom, OUT], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as host:
        try:
            require(select.select([host.stdout], [], [], 10)[0], "latest-only console did not start")
            directory = Path(host.stdout.readline().strip())
            require(directory.is_absolute() and (directory / "socket").is_socket(), "missing console socket")
            with client("--observe", directory) as observer:
                page = observer.command("history", first=1, last=3)
                require(page["lost"] and page["earliest"] == page["latest"] == 3
                        and [row["frame"] for row in page["frames"]] == [3], "console history setting ignored")
                observer.command("capture", frame=2, error="frame_evicted")
                pin = observer.command("capture", frame=3, image=True)
                require(pin["frame"] == 3 and pin["game"]["available"], "missing latest observation")
                observer.release(pin)
            host.stdin.write("quit\n")
            host.stdin.flush()
            require(host.wait(timeout=6) == 0 and not directory.exists(), "latest-only console did not close")
        finally:
            if host.poll() is None:
                host.kill()
    print("Verified latest-only Mac history and explicit eviction through an MCP observer.")


def console(executable):
    rom = FIXTURES / "inspection/named.gb"
    with subprocess.Popen([executable, "attach", rom, OUT], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as host:
        try:
            require(select.select([host.stdout], [], [], 10)[0], "console did not start")
            directory = Path(host.stdout.readline().strip())
            require(directory.is_absolute() and (directory / "socket").is_socket(), "missing console socket")
            stepped = {}
            with client("--control", directory) as driver:
                cross_door(driver, 2, 16, stepped)
                host.stdin.write("status\n")
                host.stdin.flush()
                require(host.stdout.readline().strip() == "16 8 false false", "console did not reflect automation")
            with client("--observe", directory) as observer:
                old = observer.command("capture", frame=16, image=True)
                require(old["game"]["objects"]["door"]["open"]["value"], "missing door latch")
                observer.command("resume", error="forbidden")
            with client("--observe", directory) as observer:
                observer.tool("screen", capture_id=old["capture_id"], error="capture_expired")
                new = observer.command("capture", frame=16, image=True)
                require(new["capture_id"] != old["capture_id"] and new["_png"] == old["_png"] and
                        new["game"] == old["game"], "reconnection changed the picture")
                frames = observer.command("history", first=15, last=16, fields=["door.open"])["frames"]
                require([f["fields"]["door.open"]["value"] for f in frames] == [False, True], "lost history")
                host.stdin.write("reclaim\n")
                host.stdin.flush()
                require(host.stdout.readline().strip() == "16 0 true false", "failed to return control")
                require(observer.info()["status"]["frame"] == 16, "unexpected execution on disconnect")
            paused, inputs = running_history(host, directory, stepped)
            for command in ("reclaim", "export"):
                host.stdin.write(command + "\n")
                host.stdin.flush()
                require(host.stdout.readline().strip() == f"{paused} 0 true false", "lost paused frame")
            check_export(OUT / "export", stepped, inputs)
            host.stdin.write("quit\n")
            host.stdin.flush()
            require(host.wait(timeout=6) == 0 and not directory.exists(), "console did not clean up")
        finally:
            if host.poll() is None:
                host.kill()
    print("Verified Mac control, reconnect and both latch captures during play after crossing.")
    subprocess.run(["sh", "tools/pocket/replay.sh", "headless", OUT / "export/replay.json"],
                   check=True, timeout=120)
    subprocess.run([executable, "replay", rom, OUT / "export"], check=True, timeout=90)
    print("Verified a private console export against MCP and replayed it in both players.")


def console_replay(executable):
    # Use the same recording in the real Swift player and headless runner.
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        inspect(config(work, "project.json"), "named", True)
        bundle = OUT / "named"
        command = [executable, "replay", FIXTURES / "inspection/named.gb", bundle]
        bridge = [executable, "check-report", *command[2:], work / "bridge.json"]
        env = dict(os.environ, RGB_POCKET_EVIDENCE=str(work))
        subprocess.run(bridge, check=True, env=env, timeout=15)
        subprocess.run(command, check=True, env=env, timeout=90)
        require(not list(work.glob("divergence-*.json")), "report on successful replay")
        path = bundle / "frame-5.json"
        original = path.read_bytes()
        value = json.loads(original)
        value["machine"]["memory_sha256"] = "0" * 64
        path.write_text(json.dumps(value))
        try:
            subprocess.run(bridge, check=True, env=env, timeout=15)
            result = subprocess.run(command, capture_output=True, text=True, env=env, timeout=90)
            report, = work.glob("divergence-*.json")
            require(report.read_bytes() == (work / "bridge.json").read_bytes(), "bridge comparison differs")
            require(result.returncode == 1 and "frame 5." in result.stderr and str(report) in result.stderr
                    and not report.stat().st_mode & 0o077, "missing private console comparison")
            result = subprocess.run(["sh", "tools/pocket/replay.sh", "headless", bundle / "replay.json"],
                                    capture_output=True, text=True, env=env, timeout=120)
            other, = work.glob("replay.*/divergence-*.json")
            require(result.returncode == 1 and other.read_bytes() == report.read_bytes(),
                    "console and headless comparisons differ")
            env["RGB_POCKET_EVIDENCE"] = str(report)
            result = subprocess.run(command, capture_output=True, text=True, env=env, timeout=90)
            require(result.returncode == 1 and "frame 5." in result.stderr and "Couldn’t save" in result.stderr
                    and other.read_bytes() == report.read_bytes(), "lost console write failure")
        finally:
            path.write_bytes(original)
    print("Verified matching private frame-5 comparisons and console write failure.")


if __name__ == "__main__":
    BINARY, FIXTURES, OUT = (Path(p).resolve() for p in sys.argv[1:4])
    if len(sys.argv) == 5:
        console_latest(sys.argv[4])
        console(sys.argv[4])
        console_replay(sys.argv[4])
        sys.exit(0)


    with tempfile.TemporaryDirectory(dir="/tmp") as work:
        tmp = Path(work)
        settings = config(tmp, "settings.json")
        alias = tmp / "alias.json"
        alias.symlink_to(settings)
        rejected("--headless", alias)
        rejected("--headless", config(tmp, "large.json", history_seconds=21))
        ordinary(settings)
        latest_only(config(tmp, "latest.json", history_seconds=0))
        with client("--headless", settings) as driver:
            driver.start("named")
            stepped = {}
            cross_door(driver, 1, 53, stepped)
            check_crossing(driver, stepped)
        for role in ("named", "faulty"):
            require(inspect(settings, role, True) == inspect(settings, role, False), "inspection altered replay")
        attachment(tmp, config(tmp, "owner.json", False, "named"))
        require(set(COUNTS) == NAMES, "missing tools")
        (OUT / "summary.json").write_text(json.dumps({"calls": COUNTS, "first_open_frame": 16, "outcomes": OUTCOMES}, indent=2)+"\n")
        print(f"Verified {sum(COUNTS.values())} calls across {len(COUNTS)} tools, both games and local attachment.")
