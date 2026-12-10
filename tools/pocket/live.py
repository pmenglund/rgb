"""Run one blind Pressure Plate investigation and retain only typed MCP evidence."""
import base64
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import secrets
import subprocess
import sys
import tempfile
import time

from evidence import ROLES, TOOLS, check, load, read, require, rgb_pixels

CLIENT = "codex-cli 0.174.0"
MODEL = "gpt-5.4-mini"
ALLOWED = TOOLS - {"read_memory"}
FIELDS = ("input_tokens", "cached_input_tokens", "output_tokens")
PROMPT = """Use only the pocket MCP tools. Open Pressure Plate and determine whether
the door latch and image agree when the player reaches the switch. Call sessions,
then start with run idle and rom plate. Use a fresh request_id for each control.
Stay paused and step_frame with image=true one frame at a time. Release pins after
reading them (limit eight). Step through startup until game data is available.
Walk one tile Right (set_buttons 1), then one Down (8). Each move takes up to
three frames to appear. Stop at the first door.open=true frame. Compare it with
the preceding frame. Inspect the door at tile (9,8) in both images and call
get_object for door on the opening capture. Report the first open frame and
whether the bars are still visible. Release buttons (0), resume, then pause,
and call replay_log from_cycle 0 before finishing. Return only the requested JSON."""
SCHEMA = {"type": "object", "additionalProperties": False, "required": ["frame", "bars_visible"],
          "properties": {"frame": {"type": "integer"}, "bars_visible": {"type": "boolean"}}}


def write(path, value):
    path.write_text(json.dumps(value, sort_keys=True, indent=2) + "\n")


def paths(fixtures, role):
    return [fixtures / "inspection" / (role + suffix) for suffix in (".gb", ".inspect.json")]


def command(tmp, server, fixtures, role):
    rom, descriptor = paths(fixtures, role)
    write(tmp / "project.json", dict(project="plate", control=True,
          roms=[dict(id="plate", rom=str(rom), descriptor=str(descriptor))]))
    write(tmp / "schema.json", SCHEMA)
    # Only the allowlisted MCP executable gets control. No checkout or user profile.
    settings = dict(command="/usr/bin/env", args=["-i", str(server), "--headless", str(tmp / "project.json")],
                    required=True, enabled_tools=sorted(ALLOWED), default_tools_approval_mode="approve")
    args = ["exec", "--strict-config", "--skip-git-repo-check", "--ephemeral", "--json",
            "--sandbox", "read-only", "--disable", "shell_tool", "--disable", "plugins",
            "--disable", "multi_agent", "-c", 'web_search="disabled"', "-c", 'approval_policy="never"',
            "--model", MODEL, "--output-schema", str(tmp / "schema.json"), "-o", str(tmp / "answer")]
    for key, value in settings.items():
        args.extend(["-c", f"mcp_servers.pocket.{key}={json.dumps(value)}"])
    return args + ["-"]


def transcript(events, outcomes):
    captures, doors, log, usage = {}, {}, None, None
    identity = None
    for line in events:
        event = json.loads(line)
        if event["type"] == "turn.completed":
            usage = {k: (event.get("usage") or {}).get(k) for k in FIELDS}
        if event["type"] != "item.completed" or event["item"]["type"] != "mcp_tool_call":
            continue
        item = event["item"]
        tool = item["tool"]
        require(item["server"] == "pocket" and tool in ALLOWED and len(outcomes) < 128, "unexpected tool")
        result = item.get("result") or {}
        data = result.get("structured_content") or {}
        ok = item["status"] == "completed" and bool(data) and "reason" not in data
        outcomes.append([tool, "ok" if ok else "failed"])
        if not ok:
            continue
        if tool == "start":
            identity = (data["session_id"], data["run_id"])
        elif tool in ("step_frame", "capture") and len(result["content"]) == 2:
            image = result["content"][1]
            require(identity == (data["session_id"], data["run_id"]) and image["type"] == "image"
                    and image["mimeType"] == "image/png", "unrelated capture")
            captures[data["frame"]] = (data, base64.b64decode(image["data"], validate=True))
        elif tool == "get_object" and data["object"] == "door":
            doors[item["arguments"]["capture_id"]] = data
        elif tool == "replay_log":
            log = data
    return captures, doors, log, usage


def controls(outcomes):
    ops = [tool for tool, result in outcomes if result == "ok"]
    required = iter(ops)
    require(all(tool in required for tool in ("sessions", "start", "step_frame", "set_buttons",
                                              "step_frame", "get_object", "resume", "pause", "replay_log")),
            "incomplete control sequence")


def select(bundle, captures, doors, log, answer):
    frame = answer["frame"]
    require(type(frame) is int and 2 <= frame <= 128 and type(answer["bars_visible"]) is bool
            and set(answer) == {"frame", "bars_visible"}, "invalid diagnosis")
    current = captures[frame][0]
    door = doors[current["capture_id"]]
    require(door["frame"] == frame and door["fields"] == current["game"]["objects"]["door"]
            and log["run_id"] == current["run_id"], "unrelated latch or input log")
    points = []
    for n in (frame - 1, frame):
        obs, png = captures[n]
        name = f"frame-{n}"
        obs["screen"]["png"] = name + ".png"
        points.append(dict(frame=n, cycle=obs["cycle"], observation=name + ".json"))
        write(bundle / (name + ".json"), obs)
        (bundle / (name + ".png")).write_bytes(png)
    replay = dict(**log["profile"], initial_state_sha256=log["initial_state_sha256"],
                  inputs=[i for i in log["inputs"] if i["cycle"] < current["cycle"]], checkpoints=points)
    write(bundle / "replay.json", replay)


def check_picture(png, opened):
    pixels = rgb_pixels(png)
    require(pixels[::3] == pixels[1::3] == pixels[2::3], "unexpected color")
    gray = bytearray(pixels[::3])
    art = re.findall(r'b"([0-3]{8})"', Path("examples/pressure-plate-rom/src/art.rs").read_text())
    tiles = [bytes(255 - 85*int(v) for row in art[i:i+8] for v in row) for i in (0, 8)]
    starts = [y*160+72 for y in range(64, 72)]
    tile = b"".join(gray[i:i+8] for i in starts)
    require(tile in tiles, "unrecognized door pixels")
    # Normalize only the doorway before comparing the entire P02 reference frame.
    for row, i in enumerate(starts):
        gray[i:i+8] = tiles[int(opened)][row*8:row*8+8]
    label = "plate-opens-door" if opened else "approach"
    oracle = load(Path("docs/journal/P02/replay.json"))["checks"]
    expected = next(c["screen_sha256"] for c in oracle if c["checkpoint"] == label)
    require(sha256(gray).hexdigest() == expected, "pixels outside the door differ")
    return tile == tiles[0]


def verify(bundle, revision, fixtures, *, mac=False, check_answer=True):
    report = load(bundle / "manifest.json")
    fields = "revision platform retention_days source client model role outcomes files tokens cost pricing_basis"
    require(set(report) == set((fields + " start_unix elapsed_seconds result stage server_sha256 diagnosis").split())
            and report["source"] in ("live", "offline")
            and report["result"] in ("failed", "linux_verified", "offline_verified")
            and report["stage"] in ("transition", "replay", "diagnosis", "complete")
            and report["cost"] is report["pricing_basis"] is None
            and all(type(report[k]) is int and report[k] >= 0 for k in ("start_unix", "elapsed_seconds")),
            "invalid manifest")
    usage = report["tokens"]
    require(usage is None or (set(usage) == set(FIELDS)
            and all(type(v) is int and v >= 0 for v in usage.values())), "invalid usage")
    require(report["revision"] == revision and re.fullmatch("[0-9a-f]{40}", revision)
            and report["platform"] == "Linux-x86_64" and report["retention_days"] == 90
            and report["client"] == CLIENT and report["model"] == MODEL
            and re.fullmatch("[0-9a-f]{64}", report["server_sha256"])
            and report["role"] in ROLES, "wrong recording identity")
    if mac:
        require(report["result"] == "linux_verified" and report["source"] == "live"
                and report["stage"] == "complete", "not a live recording")
    require(all(t in ALLOWED and s in ("ok", "failed") for t, s in report["outcomes"]), "unknown outcome")
    controls(report["outcomes"])
    require(set(report["diagnosis"]) == {"frame", "bars_visible"}
            and type(report["diagnosis"]["bars_visible"]) is bool, "invalid verdict")
    frame = report["diagnosis"]["frame"]
    require(type(frame) is int and 2 <= frame <= 128, "invalid transition frame")
    names = {"replay.json"} | {f"frame-{n}.{ext}" for n in (frame-1, frame) for ext in ("json", "png")}
    require(set(report["files"]) == names and {p.name for p in bundle.iterdir()} == names | {"manifest.json"},
            "missing or unapproved evidence")
    for name in names:
        data = read(bundle / name)
        require(sha256(data).hexdigest() == report["files"][name], "changed evidence")
        check("live/" + name, data)
    replay = load(bundle / "replay.json")
    for path, key in zip(paths(fixtures, report["role"]), ("rom_sha256", "descriptor_sha256")):
        require(sha256(read(path)).hexdigest() == replay[key], "wrong cartridge or descriptor")
    require(len(replay["checkpoints"]) == 2, "expected adjacent captures")
    for n, point in enumerate(replay["checkpoints"], frame - 1):
        obs = load(bundle / f"frame-{n}.json")
        require(point == dict(frame=n, cycle=obs["cycle"], observation=f"frame-{n}.json")
                and obs["frame"] == n and all(obs[key] == replay[key] for key in
                ("rom_sha256", "descriptor_sha256", "engine_revision", "startup_profile", "system")),
                "mixed checkpoint")
        objects = obs["game"]["objects"]
        require(objects["door"]["open"]["value"] is (n == frame), "wrong latch transition")
        png = read(bundle / f"frame-{n}.png")
        require(check("frame.png", png) == obs["screen"]["rgb_sha256"], "wrong screen")
        bars = check_picture(png, n == frame)
        if n < frame:
            require(bars, "incorrect initial door")
            previous = obs
        else:
            require(all(obs[k] == previous[k] for k in ("session_id", "run_id"))
                    and [objects["player"][k]["value"] for k in ("x", "y")] == [7, 9], "wrong switch")
            require(bars is (report["role"] == "faulty"), "unexpected door pixels")
            if check_answer:
                require(bars is report["diagnosis"]["bars_visible"], "incorrect diagnosis")
    return report


@contextmanager
def proxy(binary, tmp, key, stub):
    """Only the fixed Responses proxy receives the bearer credential, on stdin."""
    info = tmp / "proxy.json"
    args = [binary, "responses-api-proxy", "--server-info", info]
    if stub is not None:
        require(not key and type(stub) is int and 0 < stub <= 65535, "test requires dummy authentication")
        key = "offline-test"
        args.extend(["--upstream-url", f"http://127.0.0.1:{stub}/v1/responses"])
    require(key and key.isascii() and not any(ch.isspace() for ch in key), "missing or invalid credential")
    with subprocess.Popen(args, cwd=tmp, env={"HOME": str(tmp), "PATH": "/usr/bin:/bin"},
                          stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as child:
        try:
            child.stdin.write((key + "\n").encode())
            child.stdin.close()
            for _ in range(200):
                require(child.poll() is None, "proxy exited")
                if info.exists() and info.stat().st_size:
                    port = load(info)["port"]
                    require(type(port) is int and 0 < port <= 65535, "invalid proxy")
                    yield port
                    return
                time.sleep(.05)
            raise TimeoutError("proxy did not start")
        finally:
            child.terminate()
            try:
                child.wait(timeout=3)
            except subprocess.TimeoutExpired:
                child.kill()


def run(binary, server, fixtures, dest, revision, key, *, stub=None, role=None):
    """Only a trusted post-merge caller can supply the live key. Tests use loopback."""
    started = int(time.time())
    role = role or secrets.choice(ROLES)
    dest.mkdir(mode=0o700)
    report = dict(revision=revision, platform=platform.system()+"-"+platform.machine(), retention_days=90,
                  source="offline" if stub else "live", client=CLIENT, model=MODEL, role=role,
                  outcomes=[], files={}, tokens=None, cost=None, pricing_basis=None, start_unix=started,
                  result="failed", stage="setup")
    with tempfile.TemporaryDirectory() as name:
        tmp = Path(name)
        bundle = tmp / "selected"
        bundle.mkdir()
        try:
            require(re.fullmatch("[a-f0-9]{40}", revision), "invalid revision")
            require(subprocess.check_output([binary, "--version"], text=True, stderr=subprocess.DEVNULL,
                                            env={"HOME": name, "PATH": "/usr/bin:/bin"}).strip() == CLIENT,
                    "unexpected Codex version")
            report["server_sha256"] = sha256(server.read_bytes()).hexdigest()
            args = command(tmp, server, fixtures, role)
            env = dict(PATH="/usr/bin:/bin", HOME=name, CODEX_HOME=name)
            report["stage"] = "client"
            with proxy(binary, tmp, key, stub) as port, tempfile.TemporaryFile() as events:
                args[1:1] = ["-c", 'model_provider="pocket_proxy"', "-c",
                             'model_providers.pocket_proxy={name="Pocket",wire_api="responses",'
                             f'base_url="http://127.0.0.1:{port}/v1",supports_websockets=false}}']
                result = subprocess.run([binary, *args], input=PROMPT.encode(), stdout=events,
                                        stderr=subprocess.DEVNULL, cwd=tmp, env=env, timeout=600)
                require(events.tell() <= 32*1024*1024, "oversized transcript")
                events.seek(0)
                captures, doors, log, usage = transcript(events, report["outcomes"])
            if not stub and usage and all(type(n) is int and n >= 0 for n in usage.values()):
                report["tokens"] = usage
            require(result.returncode == 0 and usage is not None, "incomplete Codex turn")
            report["stage"] = "controls"
            controls(report["outcomes"])
            report["stage"] = "transition"
            answer = load(tmp / "answer")
            select(bundle, captures, doors, log, answer)
            report["diagnosis"] = answer
            report["files"] = {p.name: sha256(read(p)).hexdigest() for p in bundle.iterdir()}
            report["elapsed_seconds"] = int(time.time()) - started
            write(bundle / "manifest.json", report)
            verify(bundle, revision, fixtures, check_answer=False)
            report["stage"] = "replay"
            subprocess.run([server.with_name("rgb-pocket-replay"), bundle, *paths(fixtures, role)],
                           env={"RGB_POCKET_EVIDENCE": name}, check=True, timeout=45, capture_output=True)
            report["stage"] = "diagnosis"
            verify(bundle, revision, fixtures)
            report.update(result="offline_verified" if stub else "linux_verified", stage="complete")
        except Exception:
            # No exception strings, RPC arguments, model prose or failed validation inputs in CI logs.
            if report["stage"] not in ("replay", "diagnosis"):
                report["files"] = {}
                report.pop("diagnosis", None)
        for filename in report["files"]:
            (dest / filename).write_bytes(read(bundle / filename))
        report["elapsed_seconds"] = int(time.time()) - started
        write(dest / "manifest.json", report)
        print(f'Pocket {report["result"]} at {report["stage"]}. Mac acceptance pending.')
        return report["result"] != "failed"


def replay(bundle):
    require(platform.system() == "Darwin", "live comparison requires macOS")
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    fixtures = Path(os.environ.get("RGB_POCKET_FIXTURES", "target/rgb-pocket/fixtures"))
    verify(bundle, revision, fixtures, mac=True)
    for mode in ("headless", "console"):
        subprocess.run(["sh", "tools/pocket/replay.sh", mode, bundle / "replay.json"], check=True)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "replay":
        replay(Path(sys.argv[2]))
    elif sys.argv[1:] == ["run"]:
        # The runner passes the key once on stdin, outside Docker's command and environment.
        key = sys.stdin.readline(8192).strip()
        sys.exit(0 if run(Path("/client/codex"), Path("/bin/rgb-pocket-mcp"), Path("/fixtures"),
                          Path("/out/selected"), os.environ["RGB_POCKET_REVISION"], key) else 1)
    else:
        sys.exit("Usage: live.py replay BUNDLE | run")
