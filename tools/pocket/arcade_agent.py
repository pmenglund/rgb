"""Bounded, disposable control over the private Pocket MCP connection."""

import base64
from contextlib import contextmanager
from copy import deepcopy
import itertools
import json
import os
import re
import select
import subprocess
from threading import Lock
import time

MAX_FRAMES = 90_000
MAX_ACTIONS = 5_000
MAX_SECONDS = 3_600
STEP_LIMIT = 60
PUBLICATION_GAP_LIMIT = 2
REQUEST = re.compile(r"[A-Za-z0-9_-]{1,40}\Z")
FIELDS = {
    "arcade": "selected_index selected_game active_game phase".split(),
    "plate": "active x y on_switch door_open".split(),
    "lantern": "active x y light script_active".split(),
    "raven": "active mode realm room x y grounded glide hearts lives checkpoint runes score".split(),
}
BOOLEAN = {"active", "on_switch", "door_open", "script_active", "grounded", "glide", "checkpoint"}
GAMES = ("raven", "plate", "lantern")


class ArcadeError(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise ArcadeError(message)


def write_json(path, data):
    path.write_text(json.dumps(data, sort_keys=True, indent=2) + "\n")


class Pocket:
    """One local child and one outstanding JSON-RPC request, with bounded replies."""

    def __init__(self, process, timeout=10):
        self.process = process
        self.timeout = timeout
        self.rpc_id = 0
        self.control_ids = itertools.count(1)
        self.buffer = bytearray()
        init = self.rpc("initialize", {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "rgb-arcade", "version": "1"},
        })
        require("tools" in init["capabilities"], "Pocket tools unavailable")
        self.send({"method": "notifications/initialized"})
        sessions = self.call("sessions")["sessions"]
        require(len(sessions) == 1 and sessions[0]["roms"] == ["cartridge"]
                and sessions[0]["control"] is True and sessions[0]["status"] is None,
                "expected one idle controllable cartridge")
        self.session = sessions[0]["session_id"]
        self.run = "idle"
        self.status = self.control("start", "boot", rom="cartridge")
        self.run = self.status["run_id"]
        require(self.status["frame"] == self.status["cycle"] == self.status["queued"] == 0
                and self.status["running"] is False, "non-blank start")

    def send(self, message):
        self.process.stdin.write(json.dumps(dict(jsonrpc="2.0", **message)).encode() + b"\n")
        self.process.stdin.flush()

    def rpc(self, method, params):
        self.rpc_id += 1
        self.send({"id": self.rpc_id, "method": method, "params": params})
        stream = self.process.stdout.fileno()
        deadline = time.monotonic() + self.timeout
        while b"\n" not in self.buffer:
            left = deadline - time.monotonic()
            if left <= 0 or not select.select([stream], [], [], left)[0]:
                raise TimeoutError("Pocket reply timed out")
            block = os.read(stream, 32768)
            require(block, "Pocket disconnected")
            self.buffer.extend(block)
            require(len(self.buffer) <= 512 * 1024, "Pocket reply too large")
        line, _, self.buffer = self.buffer.partition(b"\n")
        reply = json.loads(line)
        require(reply.get("id") == self.rpc_id and reply.get("jsonrpc") == "2.0"
                and "result" in reply, "invalid Pocket response")
        return reply["result"]

    def call(self, name, **arguments):
        reply = self.rpc("tools/call", {"name": name, "arguments": arguments})
        data = reply["structuredContent"]
        require(json.loads(reply["content"][0]["text"]) == data, "inconsistent Pocket response")
        if reply["isError"]:
            raise ArcadeError(data["reason"])
        if len(reply["content"]) > 1:
            image = reply["content"][1]
            require(name == "screen" and image["type"] == "image"
                    and image["mimeType"] == "image/png", "unexpected Pocket picture")
            data["png"] = base64.b64decode(image["data"], validate=True)
        return data

    def command(self, name, **arguments):
        return self.call(name, session=self.session, run=self.run, **arguments)

    def control(self, name, request, **arguments):
        return self.command(name, request_id=f"a{next(self.control_ids)}-{request}", **arguments)

    def screen(self, item):
        reply = self.call("screen", capture_id=item["capture_id"])
        require(reply["frame"] == item["frame"]
                and reply["rgb_sha256"] == item["screen"]["rgb_sha256"], "picture and pin differ")
        return reply["png"]

    def release(self, item):
        self.call("release_capture", capture_id=item["capture_id"])

    def abort(self):
        if self.process.poll() is None:
            self.process.kill()


@contextmanager
def headless(binary, rom, descriptor, directory):
    directory.mkdir(mode=0o700)
    project = directory / "project.json"
    write_json(project, {"project": "arcade", "control": True, "history_seconds": 0,
                         "roms": [{"id": "cartridge", "rom": str(rom), "descriptor": str(descriptor)}]})
    with subprocess.Popen([binary, "--headless", project], cwd=directory,
                          env={"PATH": "/usr/bin:/bin", "HOME": str(directory)},
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL) as process:
        try:
            yield Pocket(process)
        finally:
            process.stdin.close()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def named(capture):
    source = capture["game"]
    if "objects" not in source:
        return None
    require(set(source["objects"]) == set(FIELDS), "unexpected inspection objects")
    result = {}
    for name, fields in FIELDS.items():
        actual = source["objects"][name]
        require(set(actual) == set(fields), "unexpected inspection fields")
        result[name] = {}
        for field in fields:
            value = actual[field]["value"]
            expected = bool if field in BOOLEAN else int
            require(type(value) is expected and (expected is bool or 0 <= value <= 255),
                    "invalid inspection value")
            result[name][field] = value
    arcade = result["arcade"]
    phase, active = arcade["phase"], arcade["active_game"]
    require(phase in (0, 1, 2) and 0 <= active <= 3
            and 1 <= arcade["selected_game"] <= 3 and 0 <= arcade["selected_index"] < 3
            and (phase == 1) == (active != 0)
            and all(result[game]["active"] == (active == i) for i, game in enumerate(GAMES, 1)),
            "inconsistent arcade state")
    raven = result["raven"]
    require(not raven["active"] or (raven["mode"] <= 7 and raven["realm"] <= 2 and raven["room"] <= 15
                                    and raven["runes"] <= 63 and raven["score"] == bin(raven["runes"]).count("1")),
            "invalid Raven state")
    return result


def transition(before, after):
    if before is None:
        return "ready" if after else None
    if after is None:
        return "unavailable"
    a, b = before["arcade"], after["arcade"]
    if (a["phase"], a["active_game"]) != (b["phase"], b["active_game"]):
        return "phase"
    if b["active_game"] == 1:
        a, b = before["raven"], after["raven"]
        if b["hearts"] < a["hearts"] or b["lives"] < a["lives"]:
            return "damage"
        if a["mode"] != b["mode"]:
            return "mode"
        if (a["realm"], a["room"]) != (b["realm"], b["room"]):
            return "room"
    return None


class Recorder:
    """Stream inputs and checkpoints while captures are still available."""

    def __init__(self, pocket, directory):
        self.pocket = pocket
        self.directory = directory
        directory.mkdir(mode=0o700)
        self.inputs = []
        self.points = {}
        self.cursor = 0
        self.page = None

    def append(self, name, value):
        with (self.directory / name).open("a") as stream:
            stream.write(json.dumps(value, separators=(",", ":")) + "\n")

    def stream_inputs(self):
        while True:
            page = self.pocket.command("replay_log", from_cycle=self.cursor, limit=128)
            require(page["run_id"] == self.pocket.run
                    and (self.page is None or all(page[key] == self.page[key]
                         for key in ("initial_state_sha256", "profile"))), "input log identity changed")
            self.page = page
            for item in page["inputs"]:
                require(item["cycle"] >= self.cursor, "input log went backwards")
                self.cursor = item["cycle"] + 1
                self.inputs.append(item)
                self.append("applied.jsonl", item)
            if len(page["inputs"]) < 128:
                return

    def step(self, item):
        self.append("frames.jsonl", item)

    def capture(self, item, png):
        n = item["frame"]
        if n not in self.points:
            stem = f"frame-{n}"
            (self.directory / (stem + ".png")).write_bytes(png)
            write_json(self.directory / (stem + ".json"),
                       dict(item, screen=dict(item["screen"], png=stem + ".png")))
            self.points[n] = {"frame": n, "cycle": item["cycle"], "observation": stem + ".json"}

    def finish(self):
        require(self.points, "missing replay checkpoints")
        self.stream_inputs()
        points = [self.points[n] for n in sorted(self.points)]
        replay = dict(self.page["profile"], initial_state_sha256=self.page["initial_state_sha256"],
                      inputs=[item for item in self.inputs if item["cycle"] < points[-1]["cycle"]],
                      checkpoints=points)
        write_json(self.directory / "replay.json", replay)
        return replay


class Controller:
    """Expose only a named observation and bounded input, never Pocket's raw tools."""

    def __init__(self, pocket, recorder, *, frames=MAX_FRAMES, actions=MAX_ACTIONS,
                 seconds=MAX_SECONDS, cancelled=lambda: False):
        require(1 <= frames <= MAX_FRAMES and 1 <= actions <= MAX_ACTIONS
                and 0 < seconds <= MAX_SECONDS, "invalid controller budget")
        self.pocket, self.recorder = pocket, recorder
        self.frame_limit, self.action_limit = frames, actions
        self.deadline = time.monotonic() + seconds
        self.cancelled = cancelled
        self.lock = Lock()
        self.replies = {}
        self.current = self.state = self.image = None
        self.frame = self.cycle = 0
        self.publication_gap = 0
        self.stopped = False

    def view(self):
        require(self.lock.acquire(blocking=False), "action_in_progress")
        try:
            return deepcopy(self.observation()), self.image
        finally:
            self.lock.release()

    def observation(self):
        if self.current is None:
            return None
        return {"capture_id": self.current["capture_id"], "frame": self.frame, "state": self.state}

    def reason(self):
        if self.cancelled():
            return "cancelled"
        if time.monotonic() >= self.deadline or self.frame >= self.frame_limit:
            return "budget"
        return None

    def act(self, request_id, buttons, frames):
        require(isinstance(request_id, str) and REQUEST.fullmatch(request_id)
                and type(buttons) is int and 0 <= buttons <= 255
                and type(frames) is int and 1 <= frames <= STEP_LIMIT, "invalid_action")
        require(self.lock.acquire(blocking=False), "action_in_progress")
        try:
            if request_id in self.replies:
                original, result = self.replies[request_id]
                require(original == (buttons, frames), "duplicate_request")
                require(result is not None, "action_outcome_unknown")
                return deepcopy(result)
            require(not self.stopped and len(self.replies) < self.action_limit and self.reason() is None,
                    "action_budget_or_stopped")
            require(not self.publication_gap or (buttons == 0 and frames == 1), "neutral_observation_required")
            self.replies[request_id] = ((buttons, frames), None)
            result = self.apply(request_id, buttons, frames)
            self.replies[request_id] = ((buttons, frames), result)
            return deepcopy(result)
        except (OSError, EOFError, KeyError):
            self.stopped = True
            self.pocket.abort()
            raise
        finally:
            self.lock.release()

    def apply(self, request_id, buttons, frames):
        pocket = self.pocket
        count = 0
        stop = None
        old = self.current
        try:
            pocket.control("set_buttons", f"{request_id}-hold", buttons=buttons)
            while count < frames and (stop := self.reason()) is None:
                item = pocket.control("step_frame", f"{request_id}-{count}")
                require(item["session_id"] == pocket.session and item["run_id"] == pocket.run
                        and item["frame"] == self.frame + 1 and item["cycle"] > self.cycle
                        and item["machine"]["buttons"] == buttons, "step did not advance expected run")
                if self.current and self.current is not old:
                    pocket.release(self.current)
                after = named(item)
                stop = transition(self.state, after)
                if self.publication_gap and after is None:
                    stop = "unavailable"
                if stop == "unavailable":
                    self.publication_gap += 1
                    if (item["game"].get("reason") != "absent_publication"
                            or self.publication_gap > PUBLICATION_GAP_LIMIT):
                        self.stopped = True
                else:
                    self.publication_gap = 0
                self.state, self.current = after, item
                self.frame, self.cycle = item["frame"], item["cycle"]
                self.recorder.step({"frame": self.frame, "cycle": self.cycle, "buttons": buttons,
                                    "state": after, "stop": stop,
                                    "update": item["game"].get("game_update"),
                                    "unavailable": item["game"].get("reason"),
                                    "rgb_sha256": item["screen"]["rgb_sha256"]})
                count += 1
                if stop:
                    break
            # Pocket stays paused. The next interval starts with neutral queued
            # input unless the next bounded action supplies a different mask.
            released = pocket.control("set_buttons", f"{request_id}-release", buttons=0)["status"]
            require(released["queued"] == 0 and released["running"] is False
                    and released["frame"] == self.frame and released["cycle"] == self.cycle,
                    "input release lost control")
            if old and self.current is not old:
                pocket.release(old)
            stop = stop or self.reason() or "completed"
            if stop in ("budget", "cancelled"):
                self.stopped = True
            if self.current and self.current is not old:
                self.image = pocket.screen(self.current)
                # Evidence beyond the current pin lives in the private recording.
                # Retain transitions and a sparse heartbeat even during long runs.
                if stop != "completed" or self.frame % 120 < count:
                    self.recorder.capture(self.current, self.image)
            self.recorder.stream_inputs()
            return {"request_id": request_id, "frames": count, "stop": stop,
                    "observation": self.observation()}
        except BaseException:
            # A timed-out command may have executed. Close its disposable
            # connection instead of issuing the operation under another ID.
            self.stopped = True
            pocket.abort()
            raise
