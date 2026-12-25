"""Local visual editor. Only named, existing room documents can be replaced."""
# SPDX-License-Identifier: MIT
import base64
from contextlib import contextmanager
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import secrets
import stat
import subprocess
from threading import Lock
import webbrowser


class Conflict(ValueError):
    pass


@contextmanager
def directory(name, parent=None):
    fd = os.open(name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent)
    try:
        yield fd
    finally:
        os.close(fd)


def read(fd, name):
    with os.fdopen(os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_NOCTTY,
                           dir_fd=fd), "rb") as stream:
        if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
            raise ValueError("Expected a regular file")
        data = stream.read(1048577)
        if len(data) > 1048576:
            raise ValueError("Asset exceeds 1 MiB")
        return data


def names(fd):
    try:
        data = read(fd, "world.json")
    except FileNotFoundError:
        return {"start": []}, False
    entries = json.loads(data)
    if not isinstance(entries, list) or not 1 <= len(entries) <= 32:
        raise ValueError("Invalid room list")
    rooms = {}
    for entry in entries:
        fields = [entry] if isinstance(entry, str) else entry
        if (not isinstance(fields, list) or not fields
                or any(not isinstance(v, str) or not re.fullmatch("[A-Za-z0-9_-]{1,64}", v) for v in fields)
                or fields[0].lower() in {r.lower() for r in rooms}
                or any(not re.fullmatch("[a-z][a-z0-9_]{0,31}", v) for v in fields[1:])
                or len(fields[1:]) != len(set(fields[1:]))):
            raise ValueError("Invalid room or object list")
        rooms[fields[0]] = fields[1:]
    return rooms, True


def validate(room, world):
    if not isinstance(room, dict) or set(room) - ({"rows", "objects"} if world else {"rows"}):
        raise ValueError("Unexpected room format")
    rows = room.get("rows")
    pattern = "[0-9a-vA-V]{20}" if world else "[013-7]{20}"
    if (not isinstance(rows, list) or len(rows) != 18
            or any(not isinstance(row, str) or not re.fullmatch(pattern, row) for row in rows)):
        raise ValueError("Expected 18 rows of 20 valid tiles")
    if set(rows[0] + rows[-1] + "".join(r[0] + r[-1] for r in rows)) - set("17"):
        raise ValueError("Enclose the room with walls or pillars")
    objects = room.get("objects", {})
    if not isinstance(objects, dict) or len(objects) > 360:
        raise ValueError("Invalid object list")
    occupied = set()
    for name, pos in objects.items():
        if (not re.fullmatch("[a-z][a-z0-9_]{0,31}", name)
                or not isinstance(pos, list) or len(pos) != 2 or any(type(v) is not int for v in pos)):
            raise ValueError("Invalid object coordinates")
        x, y = pos
        if (not 0 < x < 19 or not 0 < y < 17 or rows[y][x] in "17" or (x, y) in occupied
                or (name == "bat" and y > 8)
                or (name == "chest" and (x >= 18 or rows[y][x+1] in "17"))):
            raise ValueError(f"Move {name} onto clear floor with room to move")
        occupied.add((x, y))
    if objects:
        # Fixed map triggers and the inventory strip are drawn over the floor.
        for name, (x, y) in objects.items():
            if ((x, y) == (17, 1) or (y == 9 and (
                    (name == "hero" and x in (1, 18)) or (name == "key" and x == 18)
                    or (name == "chest" and x == 1)))):
                raise ValueError(f"Keep {name} clear of the arch and inventory")
    return objects.keys()


def document(fd, name, world, roles):
    data = read(fd, name + ".json")
    room = json.loads(data)
    if validate(room, world) != set(roles):
        raise ValueError("Object names must match world.json")
    return dict(name=name, room=room, revision=sha256(data).hexdigest())


def snapshot():
    with directory("assets") as assets, directory("rooms", assets) as rooms:
        order, world = names(assets)

        def png(name):
            return "data:image/png;base64," + base64.b64encode(read(assets, name)).decode("ascii")

        return dict(tiles=png("tiles.png"), sprites=png("sprites.png") if world else None,
                    rooms=[document(rooms, name, world, order[name]) for name in order])


def save(body):
    if not isinstance(body, dict) or set(body) != {"name", "room", "revision"}:
        raise ValueError("Invalid edit")
    name, room = body["name"], body["room"]
    with directory("assets") as assets, directory("rooms", assets) as rooms:
        order, world = names(assets)
        if name not in order:
            raise ValueError("Unknown room")
        before = document(rooms, name, world, order[name])
        if validate(room, world) != validate(before["room"], world):
            raise ValueError("Move the existing objects only")
        if before["revision"] != body["revision"]:
            raise Conflict("File changed on disk. Reload before editing again.")
        data = (json.dumps(room, indent=2) + "\n").encode()
        temp = ".edit-" + secrets.token_hex(16)
        flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW
        fd = os.open(temp, flags, 0o600, dir_fd=rooms)
        try:
            with os.fdopen(fd, "wb") as stream:
                stream.write(data)
            if before != document(rooms, name, world, order[name]):
                raise Conflict("File changed on disk. Reload before editing again.")
            os.replace(temp, name + ".json", src_dir_fd=rooms, dst_dir_fd=rooms)
        except BaseException:
            os.unlink(temp, dir_fd=rooms)
            raise
        return {"revision": sha256(data).hexdigest()}


class Handler(BaseHTTPRequestHandler):
    files = {"/": ("editor.html", "text/html"), "/editor.js": ("editor.js", "text/javascript")}
    endpoint = "/rooms"

    def data(self, body):
        return snapshot() if self.command == "GET" else save(body)

    timeout = 5

    def log_message(self, *args):
        pass

    def reply(self, status, body, mime="application/json"):
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Security-Policy", "default-src 'none'; script-src 'self'; "
                         "style-src 'self' 'unsafe-inline'; img-src data:; connect-src 'self'; "
                         "base-uri 'none'; frame-ancestors 'none'; form-action 'none'")
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.headers.get("Host") != self.server.host:
            return self.reply(403, "Invalid host")
        if self.command == "GET" and self.path in self.files:
            name, mime = self.files[self.path]
            return self.reply(200, Path(__file__).parent.joinpath(name).read_bytes(), mime)
        token = self.headers.get("X-RGB", "")
        if (self.path != self.endpoint or not token.isascii() or not secrets.compare_digest(token, self.server.key)
                or (self.command == "POST" and self.headers.get("Origin") != "http://" + self.server.host)):
            return self.reply(403, "Invalid editor session")
        try:
            if self.command == "GET":
                body = None
            else:
                size = int(self.headers.get("Content-Length", "0"))
                if (not 0 < size <= 65536 or self.headers.get("Transfer-Encoding")
                        or self.headers.get_content_type() != "application/json"):
                    return self.reply(400, "Expected a small JSON document")
                body = json.loads(self.rfile.read(size))
            with self.server.lock:
                data = self.data(body)
        except Conflict as exc:
            return self.reply(409, str(exc))
        except (OSError, ValueError, RecursionError, subprocess.SubprocessError) as exc:
            return self.reply(400, str(exc))
        self.reply(200, data)

    do_POST = do_GET


def serve(no_open, handler=Handler, session=None):
    if handler is Handler:
        snapshot()
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        server.session = session
        server.lock = Lock()
        server.host = "127.0.0.1:" + str(server.server_port)
        server.key = secrets.token_urlsafe()
        url = "http://" + server.host + "/#" + server.key
        print(url, flush=True)
        if session is None:
            print("Run rgb dev in another terminal for live preview. Ctrl-C closes the editor.", flush=True)
        else:
            print("Ctrl-C closes the session.", flush=True)
        if not no_open:
            webbrowser.open(url)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
