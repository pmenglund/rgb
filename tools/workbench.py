"""CLI and authenticated loopback adapters for the studio and Pocket debugger."""
# SPDX-License-Identifier: MIT
from base64 import b64encode
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import secrets
import subprocess

from map_editor import Handler, Conflict, directory, read, serve

ROOT = Path(__file__).resolve().parent.parent
STUDIO = ROOT / "tools/studio"
KEYS = ("right", "left", "up", "down", "a", "b", "select", "start")


def build_tool(studio=True):
    manifest = STUDIO if studio else ROOT / "tools/rom"
    name = "rgb-studio" if studio else "inspect"
    output = manifest / "target"
    subprocess.run(["cargo", "build", "--quiet", "--release", "--locked", "--offline",
                    "--manifest-path", manifest / "Cargo.toml", "--target-dir", output, "--bin", name],
                   cwd=ROOT, check=True)
    return output / "release" / name


def files(page):
    return {"/": (f"studio/{page}.html", "text/html"),
            "/ui.js": (f"studio/{page}.js", "text/javascript"),
            "/theme.css": ("studio/theme.css", "text/css")}


class World(Handler):
    endpoint = "/world"
    files = files("world")

    def data(self, body):
        with directory("assets") as assets:
            before = read(assets, "studio.json")
            if (json.loads(before).get("version") == 3 or
                    isinstance(body, dict) and isinstance(body.get("world"), dict)
                    and body["world"].get("version") == 3):
                raise ValueError("Objects projects require an updated RGB Studio for Mac")
            revision = sha256(before).hexdigest()
            if self.command == "GET":
                return dict(world=json.loads(before), revision=revision)
            if not isinstance(body, dict) or set(body) != {"revision", "world"}:
                raise ValueError("Expected a Studio document")
            if body["revision"] != revision:
                raise Conflict("World changed on disk. Reload before saving.")
            data = (json.dumps(body["world"], indent=2, allow_nan=False) + "\n").encode()
            result = subprocess.run([self.server.session, "--check-studio"], input=data,
                                    capture_output=True, timeout=5)
            if result.returncode:
                raise ValueError(result.stderr.decode(errors="replace")[:400])
            temp = ".world-" + secrets.token_hex(16)
            fd = os.open(temp, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600, dir_fd=assets)
            try:
                with os.fdopen(fd, "wb") as stream:
                    stream.write(data)
                if before != read(assets, "studio.json"):
                    raise Conflict("World changed on disk. Reload before saving.")
                os.replace(temp, "studio.json", src_dir_fd=assets, dst_dir_fd=assets)
            except BaseException:
                os.unlink(temp, dir_fd=assets)
                raise
            return dict(revision=sha256(data).hexdigest())


def publish(entries):
    # Keep the files open until all images and the final scenario are durable.
    created = []
    with ExitStack() as stack:
        try:
            for fd, name, data in entries:
                tmp = ".record-" + secrets.token_hex(16)
                out = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600, dir_fd=fd)
                stack.callback(os.close, out)
                try:
                    with os.fdopen(out, "wb", closefd=False) as stream:
                        stream.write(data)
                    os.fsync(out)
                    os.link(tmp, name, src_dir_fd=fd, dst_dir_fd=fd, follow_symlinks=False)
                    created.append((fd, name, out))
                finally:
                    os.unlink(tmp, dir_fd=fd)
                os.fsync(fd)
        except BaseException:
            for fd, name, out in reversed(created):
                try:
                    if os.path.samestat(os.fstat(out), os.stat(name, dir_fd=fd, follow_symlinks=False)):
                        os.unlink(name, dir_fd=fd)
                        os.fsync(fd)
                except OSError:
                    pass
            raise


class Session:
    def __init__(self, child, name):
        self.child, self.name = child, name
        self.steps, self.shots = [], {}
        self.saved = False
        self.frame = 0

    def send(self, cmd):
        if not isinstance(cmd, dict) or self.saved:
            raise ValueError("Start a new session")
        if cmd.get("action") in ("mark", "save"):
            if not self.name or not self.steps or not self.meta.get("state"):
                raise ValueError("Advance to a frame with published game state first")
            step = self.steps[-1]
            if "expect" not in step:
                if len(self.shots) >= 64:
                    raise ValueError("A scenario can have up to 64 checkpoints")
                key = f"{self.name}-{self.frame}"
                step.update(expect=self.meta["state"], expect_screenshot=key)
                self.shots[key] = self.png
            if cmd["action"] == "save":
                with directory("tests") as tests:
                    try:
                        os.mkdir("golden", 0o700, dir_fd=tests)
                    except FileExistsError:
                        pass
                    with directory("golden", tests) as golden:
                        entries = [(golden, k+".png", v) for k, v in self.shots.items()]
                        entries.append((tests, self.name+".json", (json.dumps(self.steps, indent=2)+"\n").encode()))
                        for fd, name, _ in entries:
                            if name in os.listdir(fd):
                                raise Conflict(f"{name} exists. Choose a new recording name.")
                        publish(entries)
                self.saved = True
            return dict(saved=self.saved, checkpoints=len(self.shots))
        count, mask, address = (cmd.get(k, 0) for k in ("frames", "mask", "address"))
        for val, limit in ((count, 120), (mask, 255), (address, 0xffc0)):
            if type(val) is not int or not 0 <= val <= limit:
                raise ValueError("Invalid frame count, button mask or memory range")
        buttons = [key for i, key in enumerate(KEYS) if mask & (1 << i)]
        if self.name and count:
            last = self.steps[-1] if self.steps else None
            extend = last and last["buttons"] == buttons and "expect" not in last and last["frames"]+count <= 3600
            if self.frame+count > 36000 or (not extend and len(self.steps) >= 1000):
                raise ValueError("Recording limit reached. Pause and save now.")
        request = dict(frames=count, mask=mask, address=address)
        if cmd.get("field") and not self.name:
            if not isinstance(cmd["field"], str) or type(cmd.get("value")) not in (int, bool):
                raise ValueError("Expected a state field and an integer or boolean")
            request.update(field=cmd["field"], value=cmd["value"])
        self.child.stdin.write((json.dumps(request)+"\n").encode())
        self.child.stdin.flush()
        line = self.child.stdout.readline(65536)
        if not line:
            raise ValueError("Player stopped. Check the terminal for details.")
        self.meta = json.loads(line)
        self.png = self.child.stdout.read(self.meta.pop("size"))
        self.frame = self.meta["frame"]
        if self.name and count:
            if extend:
                last["frames"] += count
            else:
                self.steps.append(dict(frames=count, buttons=buttons))
        return dict(self.meta, name=self.name, image="data:image/png;base64,"+b64encode(self.png).decode())


class Player(Handler):
    endpoint = "/frame"
    files = files("play")

    def data(self, body):
        return self.server.session.send({} if self.command == "GET" else body)


def build_report():
    rom = Path(subprocess.check_output(["./play", "--build-report"], text=True).strip())
    try:
        report(rom, 120, False)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        # The cartridge is already published. A game may intentionally start with the LCD off.
        print(f"Built the cartridge. Performance sampling unavailable: {error}")


def report(rom, frames, as_json):
    if not 1 <= frames <= 3600:
        raise ValueError("Use 1..3600 idle frames")
    metrics = json.loads(subprocess.check_output([build_tool(), "stats", rom, str(frames)]))
    if as_json:
        print(json.dumps(metrics, indent=2))
        return
    sample = metrics["sample"]
    print(f"{rom.name} · {metrics['cartridge']} byte cartridge · {frames} idle frames")
    for label, used, cap in (("Fixed ROM extent", metrics["rom"], metrics["fixed_max"]),
                             ("Static WRAM", metrics["static_wram"], metrics["wram_max"]),
                             ("Active sprites", sample["sprites"], 40), ("Per scanline", sample["line"], 10),
                             ("Longest frame", sample["longest"], sample["normal"])):
        fill = min(20, round(20*used/cap))
        print(f"{label:18} {'█'*fill}{'·'*(20-fill)} {used:>6} / {cap}" + (" OVER" if used > cap else ""))
    print(f"Battery RAM {metrics['sram']} bytes · frames over budget {sample['stretched']} · "
          f"lowest sampled SP ${sample['sampled_min_sp']:04X}")
    print("Static RAM excludes the stack. Frame samples include LCD-off time.")


def launch(args):
    if args.action == "edit":
        with directory("assets") as assets:
            read(assets, "studio.json")
        return serve(args.no_open, World, build_tool(False))
    if args.action != "stats" and b"--debug-build" not in Path("play").read_bytes():
        raise ValueError("This game predates the Studio launcher. Use a new starter for debug and record.")
    name = getattr(args, "name", None)
    if name is not None:
        if not re.fullmatch("[a-zA-Z0-9_-]{1,48}", name):
            raise ValueError("Use a scenario name of 1..48 letters, digits, - or _")
        with directory("tests") as tests:
            if name+".json" in os.listdir(tests):
                raise ValueError("Choose a new test name")
    preview = args.action == "stats"
    rom = Path(subprocess.check_output(["./play", "--preview" if preview else "--debug-build"],
                                       text=True).strip())
    if preview:
        return report(rom, args.frames, args.json)
    command = [build_tool(), "record" if name else "debug", rom]
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as player:
        try:
            session = Session(player, name)
            session.send({})
            return serve(args.no_open, Player, session)
        finally:
            player.terminate()
