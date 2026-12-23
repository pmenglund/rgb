"""Run a separately authorized Arcade trial with the pinned isolated Codex client."""

import argparse
from contextlib import contextmanager
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from itertools import pairwise
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile
from threading import Lock, Thread
import time

from arcade_agent import MAX_ACTIONS, MAX_FRAMES, MAX_SECONDS, require, write_json
from live import CLIENT, MODEL, proxy, rgb_pixels

CONTROLS = """Use only the arcade MCP tools. view reads the stopped picture and named fields;
act holds a mask for 1–60 pictures and may stop early. Give each intended action a
unique request_id. If act reports an unavailable observation, try one neutral
picture with buttons=0 and frames=1. Bits from least significant to most are Right, Left, Up, Down,
A, B, Select, Start. In the arcade menu, move with Up or Down and confirm with A,
then release it. Do not use the return shortcut."""
PROMPTS = {
    "door": """Select Pressure Plate in the arcade menu. Investigate whether the bars at
pixel (72,64), size 8×8, reflect the latch when you step on the pressure plate.
Begin at tile (6,8), move Right to (7,8), release, then Down to (7,9). Use single
picture steps and view the consecutive frame before the latch opens and the first
open frame. View a later picture too. Return first_open_frame, bars_visible,
first_disagreement (null when the picture agrees), and captures
(the three capture IDs, oldest first).""",
    "raven": """Select The Lost Raven and play through the end credits. Use the screen and
named fields to decide where to go. A jumps and can jump again in midair.
Hold A to glide while falling. B casts. Up activates a goal. Start pauses.
Use short inputs and release A to jump again. When Credits appears, hold neutral
for 40 pictures to let the display settle and use view. Report reached_credits, a boolean.""",
}
DOOR = {
    "type": "object", "additionalProperties": False,
    "required": ["first_open_frame", "bars_visible", "first_disagreement", "captures"],
    "properties": {"first_open_frame": {"type": "integer"}, "bars_visible": {"type": "boolean"},
                   "first_disagreement": {"type": ["integer", "null"]},
                   "captures": {"type": "array", "items": {"type": "string"}}},
}
RAVEN = {"type": "object", "additionalProperties": False, "required": ["reached_credits"],
         "properties": {"reached_credits": {"type": "boolean"}}}
OUTPUT_TOKENS = 1024
MAX_BODY = 8 * 1024 * 1024


class Budget:
    def __init__(self, requests, tokens, cost, input_rate, output_rate, seconds):
        self.requests, self.tokens, self.cost = requests, tokens, cost
        self.input_rate, self.output_rate = input_rate, output_rate
        self.deadline = time.monotonic() + seconds
        self.lock = Lock()

    def reserve(self, payload, body_size):
        require(payload.get("model") == MODEL, "unexpected model")
        require(not any(payload.get(key) for key in ("previous_response_id", "conversation", "background")),
                "unmetered continuation")
        # Charge every supplied UTF-8 byte as a token, including the base64
        # text for pictures. Also reserve a fixed allowance for service framing.
        # Apply approved upper-bound rates and never refund failed requests.
        input_tokens = body_size + 8192
        total = input_tokens + OUTPUT_TOKENS
        cost = (input_tokens * self.input_rate + OUTPUT_TOKENS * self.output_rate + 999_999) // 1_000_000
        with self.lock:
            require(self.requests >= 1 and total <= self.tokens and cost <= self.cost
                    and time.monotonic() < self.deadline, "live budget exceeded")
            self.requests -= 1
            self.tokens -= total
            self.cost -= cost
        payload["max_output_tokens"] = OUTPUT_TOKENS
        payload["store"] = False


@contextmanager
def metered_proxy(upstream, budget):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            forwarded = False
            try:
                size = int(self.headers.get("Content-Length", "-1"))
                require(self.path == "/v1/responses" and 0 < size <= MAX_BODY, "unsupported proxy request")
                self.connection.settimeout(10)
                data = json.loads(self.rfile.read(size))
                budget.reserve(data, size)
                require(time.monotonic() < budget.deadline, "live budget expired")
                child = HTTPConnection("127.0.0.1", upstream, timeout=15)
                try:
                    child.request("POST", "/v1/responses", json.dumps(data),
                                  {"Content-Type": "application/json"})
                    response = child.getresponse()
                    self.send_response(response.status)
                    self.send_header("Content-Type", response.headers.get("Content-Type", "application/json"))
                    self.end_headers()
                    forwarded = True
                    while (block := response.read1(8192)):
                        require(time.monotonic() < budget.deadline, "live budget expired")
                        self.wfile.write(block)
                        self.wfile.flush()
                finally:
                    child.close()
            except (OSError, ValueError, TypeError, AttributeError):
                if not forwarded:
                    self.send_error(429)

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as relay:
        worker = Thread(target=relay.serve_forever, daemon=True)
        worker.start()
        try:
            yield relay.server_port
        finally:
            relay.shutdown()
            worker.join(2)


def histories(directory, file):
    return [json.loads(line) for line in (directory / file).read_text().splitlines()]


def bars(png):
    pixels = rgb_pixels(png)
    doorway = []
    table = {0: 0, 10: 85, 21: 170, 31: 255}
    for y in range(64, 72):
        for x in range(72, 80):
            pos = (y * 160 + x) * 3
            shades = {c >> 3 for c in pixels[pos:pos + 3]}
            require(len(shades) == 1 and next(iter(shades)) in table, "unknown doorway color")
            doorway.append(table[shades.pop()])
    art = Path("examples/pressure-plate-rom/src/art.rs").read_text()
    rows = re.findall(r'b"([0-3]{8})"', art)
    tiles = [bytes(255 - 85 * int(v) for row in rows[i:i + 8] for v in row) for i in (0, 8)]
    require(bytes(doorway) in tiles and tiles[0] != tiles[1], "unknown doorway picture")
    return bytes(doorway) == tiles[0]


def grade(scenario, directory, answer):
    frames = histories(directory, "frames.jsonl")
    require(frames and all(b["frame"] == a["frame"] + 1 for a, b in pairwise(frames)),
            "missing frame history")
    named = [item for item in frames if item["state"]]
    require(named and named[0]["state"]["arcade"]["phase"] == 0, "arcade menu was skipped")
    if scenario == "raven":
        trail = [row["state"]["raven"] for row in named if row["state"]["raven"]["active"]]
        modes = [(row["mode"], row["realm"]) for row in trail]
        changes = [current for previous, current in pairwise(modes) if previous != current]
        require(trail and modes[0] == (0, 0) and modes[-1] == (7, 2)
                and [realm for mode, realm in changes if mode == 4] == [0, 1, 2]
                and answer == {"reached_credits": True}, "Raven did not reach verified Credits")
        return
    latch = next(item for item in named if item["state"]["plate"]["door_open"])
    open_frame = latch["frame"]
    require([latch["state"]["plate"][key] for key in ("x", "y", "on_switch")] == [7, 9, True],
            "Plate did not open on the switch")
    ids = answer.get("captures", [])
    require(len(ids) == 3 and len(set(ids)) == 3, "missing capture references")
    views = {item["capture_id"]: item for item in histories(directory, "viewed.jsonl")}
    before, current, later = [views[key] for key in ids]
    require(before["frame"] == open_frame - 1 and current["frame"] == open_frame < later["frame"]
            and later["state"]["plate"]["door_open"]
            and not before["state"]["plate"]["door_open"], "stale or unrelated Plate views")
    preceding, first, following = [bars((directory / f"frame-{item['frame']}.png").read_bytes())
                                   for item in (before, current, later)]
    require(preceding and first == following and answer == {"first_open_frame": open_frame,
            "bars_visible": first, "first_disagreement": open_frame if first else None,
            "captures": ids}, "incorrect Plate diagnosis")


def grader_environment():
    # No provider or user configuration reaches the build or oracle processes.
    return {name: os.environ[name] for name in
            ("PATH", "HOME", "TMPDIR", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "SDKROOT", "DEVELOPER_DIR")
            if name in os.environ}


def trial(args, run, cartridge, descriptor, port):
    run.mkdir(mode=0o700)
    evidence = run / "bridge"
    schema = run / "schema.json"
    answer = run / "answer.json"
    write_json(schema, DOOR if args.scenario == "door" else RAVEN)
    bridge = Path(__file__).with_name("arcade-agent.py").resolve()
    tool_args = ["-E", "-s", "-B", str(bridge), "--pocket", str(args.pocket), "--rom", str(cartridge),
                 "--descriptor", str(descriptor), "--evidence", str(evidence),
                 "--frames", str(args.frames), "--actions", str(args.actions), "--seconds", str(args.seconds)]
    settings = dict(command="/usr/bin/env", args=["-i", str(args.python), *tool_args],
                    required=True, enabled_tools=["act", "view"], default_tools_approval_mode="approve")
    command = [args.codex, "exec", "--strict-config", "--skip-git-repo-check", "--ephemeral",
               "--sandbox", "read-only", "--disable", "shell_tool", "--disable", "plugins",
               "--disable", "multi_agent", "-c", 'web_search="disabled"', "-c", 'approval_policy="never"',
               "--model", MODEL, "--output-schema", str(schema), "-o", str(answer),
               "-c", 'model_provider="arcade_metered"',
               "-c", 'model_providers.arcade_metered={name="Arcade",wire_api="responses",'
                     f'base_url="http://127.0.0.1:{port}/v1",supports_websockets=false}}']
    for key, value in settings.items():
        command.extend(["-c", f"mcp_servers.arcade.{key}={json.dumps(value)}"])
    subprocess.run([*command, "-"], cwd=run, env={"HOME": str(run), "CODEX_HOME": str(run),
                   "PATH": "/usr/bin:/bin"}, input=CONTROLS + "\n" + PROMPTS[args.scenario],
                   text=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                   timeout=args.seconds, check=True)
    bundle = evidence / "replay"
    replay = json.loads((bundle / "replay.json").read_text())
    result = subprocess.check_output([args.pocket.with_name("rgb-pocket-replay"), bundle, cartridge, descriptor],
                                     text=True, stdin=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=300,
                                     env={"RGB_POCKET_EVIDENCE": str(run)})
    require(f"through frame {replay['checkpoints'][-1]['frame']}." in result, "incomplete replay")
    grade(args.scenario, bundle, json.loads(answer.read_text()))
    if args.scenario == "raven":
        # Only the trusted grader sees the host oracle and raw telemetry.
        env = grader_environment()
        subprocess.run(["sh", "tools/build-multicart-probe.sh", run], check=True, env=env, stdin=subprocess.DEVNULL)
        subprocess.run(["rustc", "--edition=2021", "-O", "-D", "warnings",
                        "examples/lost-raven-rom/tests/routes.rs", "-o", run / "routes"], check=True, env=env,
                       stdin=subprocess.DEVNULL)
        result = subprocess.check_output([args.python, "-B", "tools/pocket/arcade_route.py",
                                          bundle, cartridge, run], timeout=300, env=env, stdin=subprocess.DEVNULL)
        write_json(run / "independent.json", json.loads(result))


def main():
    os.environ.pop("OPENAI_API_KEY", None)
    parser = argparse.ArgumentParser(description=__doc__,
        epilog="Supply the approved proxy credential on standard input from a trusted secret source.")
    for name in ("codex", "pocket", "python", "evidence"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("frames", "actions", "seconds", "requests", "tokens"):
        parser.add_argument(f"--{name}", type=int, required=True)
    parser.add_argument("--cost-microusd", type=int, required=True, help="total approved budget in microdollars")
    parser.add_argument("--input-rate", type=int, required=True,
                        help="approved upper-bound input price in microdollars per million tokens")
    parser.add_argument("--output-rate", type=int, required=True,
                        help="approved upper-bound output price in microdollars per million tokens")
    parser.add_argument("scenario", choices=("door", "raven"))
    parser.add_argument("fixtures", type=Path, nargs="+")
    args = parser.parse_args()
    require(os.environ.get("RGB_ARCADE_LIVE_APPROVED") == "1", "explicit trusted live approval required")
    require(all(n > 0 for n in (args.requests, args.tokens, args.cost_microusd, args.input_rate,
                               args.output_rate)) and 0 < args.frames <= MAX_FRAMES
            and 0 < args.actions <= MAX_ACTIONS and 0 < args.seconds <= MAX_SECONDS,
            "invalid live limits")
    require(len(args.fixtures) == (2 if args.scenario == "door" else 1), "wrong fixture count")
    args.evidence = args.evidence.resolve()
    args.evidence.mkdir(mode=0o700)
    for name in ("codex", "pocket", "python"):
        setattr(args, name, getattr(args, name).resolve(strict=True))
    require(subprocess.check_output([args.codex, "--version"], text=True, cwd=args.evidence, stdin=subprocess.DEVNULL,
                                    env={"HOME": str(args.evidence), "PATH": "/usr/bin:/bin"}).strip() == CLIENT,
            "unexpected Codex version")
    carts = [[(item / f"rgb-multicart.{suffix}").resolve(strict=True)
              for suffix in ("gbc", "inspect.json")] for item in args.fixtures]
    secrets.SystemRandom().shuffle(carts)
    budget = Budget(args.requests, args.tokens, args.cost_microusd, args.input_rate, args.output_rate, args.seconds)
    with tempfile.TemporaryDirectory() as place:
        require(not sys.stdin.isatty(), "supply a private credential stream")
        with proxy(args.codex, Path(place), sys.stdin.readline(4096).rstrip("\r\n"), None) as upstream:
            with metered_proxy(upstream, budget) as port:
                for index, (cart, descriptor) in enumerate(carts):
                    result = {"scenario": args.scenario, "result": "failed"}
                    run = args.evidence / f"trial-{index}"
                    try:
                        trial(args, run, cart, descriptor, port)
                        result["result"] = "diagnosis_verified" if args.scenario == "door" else "pocket_replay_verified"
                        if args.scenario == "raven":
                            result.update(pyboy="passed", host_rules="passed", mac_replay_viewer="pending")
                    except (OSError, ValueError, KeyError, StopIteration, subprocess.SubprocessError) as error:
                        result["failure"] = type(error).__name__
                    finally:
                        write_json(run / "result.json", result)
                    print(f"Arcade {args.scenario} trial {index + 1}: {result['result']}")
    require(all(json.loads(path.read_text())["result"] != "failed"
                for path in args.evidence.glob("trial-*/result.json")), "one or more live trials failed")


if __name__ == "__main__":
    main()
