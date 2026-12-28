"""Drive the shipping editor in Chrome against a disposable copy of the dungeon."""
# SPDX-License-Identifier: MIT
import json
import io
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import threading

import map_editor
import workbench

ROOT = Path(__file__).resolve().parents[1]
TEST = b"""
ready.then(async () => {
  function check(ok, name) { if (!ok) throw Error(name); }
  function click(selector) { document.querySelector(selector).click(); }
  function key(key) { board.dispatchEvent(new KeyboardEvent("keydown", {key})); }
  click('#objects button[value="hero"]');
  // The legacy fixture serves the same images. Native tests exercise the write endpoint.
  if (!project.art) setupArt(null);
  click("#editArt");
  check(el("sheet").value === "sprites.png/0", "hero artwork");
  click("#shades button[value='2']");
  click("#pixels button");
  check(!el("saveArt").disabled, "paint sprite");
  click("#back");
  check(el("saveArt").disabled, "undo sprite");
  click("#cancel");
  key("ArrowLeft");
  key(" ");
  check(room.objects.hero[0] === 8 && dirty(), "hero");
  window.confirm = () => false;
  click('button[value="crypt"]');
  check(current.name === "hall", "lost edit");
  click('#palette button[value="3"]');
  click("#fill");
  key(" ");
  check(room.rows[9][9] === "3", "fill");
  click("#undo");
  check(room.rows[9][9] === "4", "undo");
  click("#redo");
  check(room.rows[9][9] === "3", "redo");
  click("#undo");
  click("#paint");
  key(" ");
  check(room.rows[9][8] === "3" && room.rows[9][9] === "4", "paint");
  await el("save").onclick();
  check(!dirty() && el("status").textContent === "Saved hall", "save");
  click('button[value="crypt"]');
  check(current.name === "crypt" && el("objects").childElementCount === 2, "room switch");
  return fetch("/passed");
}).catch(() => fetch("/failed"));
"""


STUDIO_TEST = b"""
ready.then(async () => {
  function check(ok, name) { if (!ok) throw Error(name); }
  const key = (id, key) => el(id).dispatchEvent(new KeyboardEvent("keydown", {key}));
  const original = data.art[32];
  el("art").click();
  el("bank").value = "32";
  el("bank").onchange();
  el("ink").children[2].click();
  key("pixels", " ");
  check(data.art[32] !== original, "pixel edit");
  el("undo").click();
  check(data.art[32] === original, "art undo");
  el("later").click();
  check(index===1 && room().id===0, "reorder preserves ID");
  el("earlier").click();
  check(index===0 && !dirty(), "restore order");
  window.prompt = () => "Balcony";
  el("add").click();
  el("place").click();
  key("board", "ArrowRight");
  key("board", " ");
  el("target").value = "Crown";
  el("target").onchange();
  check(room().name === "Balcony" && object().target === "Crown", "door");
  el("spawn").click();
  key("board", "ArrowDown");
  key("board", " ");
  check(room().spawn[1] === 10, "spawn");
  await el("save").onclick();
  check(!dirty() && (await request()).world.rooms[10].objects[0].target === "Crown", "save");
  window.confirm = () => true;
  el("remove").click();
  check(data.rooms.length === 10 && dirty(), "delete");
  let warned = false;
  window.confirm = message => {warned = message.includes("checkpoints"); return false;};
  await el("save").onclick();
  check(warned && dirty(), "save compatibility warning");
  return fetch("/passed");
}).catch(() => fetch("/failed"));
"""


class BrowserTest(map_editor.Handler):
    script = TEST

    def do_GET(self):
        if self.path in ("/passed", "/failed"):
            self.server.passed = self.path == "/passed"
            self.server.finished.set()
            return self.reply(200, "done")
        super().do_GET()

    def reply(self, status, body, mime="application/json"):
        if mime == "text/javascript":
            body += self.script
        super().reply(status, body, mime)


class CharacterBrowser(BrowserTest):
    # The native save endpoint is covered by the clean-install replay.
    def data(self, body):
        snapshot = super().data(body)
        snapshot["art"] = {"metasprite.json": "preview"}
        snapshot["metasprite"] = json.loads(Path("assets/metasprite.json").read_bytes())
        return snapshot

    script = b"""
ready.then(() => {
  function check(ok) { if (!ok) throw Error("pose editor"); }
  el("editCharacter").click();
  check(el("pixels").childElementCount === 256 && el("preview").width === 16);
  el("sheet").value = "metasprite.json/3";
  el("sheet").onchange();
  el("shades").querySelector('button[value="2"]').click();
  el("pixels").lastElementChild.click();
  check(el("preview").getContext("2d").getImageData(15,15,1,1).data[0] === 85);
  el("mirror").click();
  check(el("preview").style.transform === "scaleX(-1)");
  el("back").click();
  check(el("saveArt").disabled);
  const grid = el("pixels");
  const point = (n) => {
    const cell = grid.children[n].getBoundingClientRect();
    return {pointerId:1, button:0, clientX:cell.x+cell.width/2, clientY:cell.y+cell.height/2};
  };
  grid.onpointerdown(point(0));
  grid.onpointermove(point(15));
  grid.onpointerup(point(15));
  const row = el("preview").getContext("2d").getImageData(0,0,16,1).data;
  check(row.every((v,i) => i%4 === 3 || v === 85));
  el("back").click();
  check(el("saveArt").disabled);
  el("sheet").value = "tiles.png/0";
  el("sheet").onchange();
  check(el("pixels").childElementCount === 64 && el("preview").width === 8);
  check(el("mirror").hidden && !el("preview").style.transform);
  return fetch("/passed");
}).catch(() => fetch("/failed"));
"""


class StudioBrowser(BrowserTest, workbench.World):
    script = STUDIO_TEST


class PlayerBrowser(BrowserTest, workbench.Player):
    script = b"""
ready.then(async () => {
  if (!recording) {
    el("field").value="column";
    el("value").value="3";
    await el("skip").onclick();
    if (!el("status").textContent.startsWith("Breakpoint") ||
        el("frame").textContent !== "Frame 3") throw Error("breakpoint");
  } else {
    await el("step").onclick();
    await el("mark").onclick();
    await el("skip").onclick();
    await el("save").onclick();
    if (!finished || !el("count").textContent.startsWith("2 ")) throw Error("recording");
  }
  return fetch("/passed");
}).catch(() => fetch("/failed"));
"""


class FrameFixture:
    """Substitute the ROM process only. Real cartridge coverage lives in test_studio."""
    def __init__(self):
        self.stdin = self
        self.frame = 0
        self.png = (ROOT/"examples/pressure-plate-rom/templates/relay/tests/golden/dock.png").read_bytes()

    def flush(self):
        pass

    def write(self, raw):
        request = json.loads(raw)
        stopped = request.get("field") == "column" and request["value"] == 3
        self.frame += 3 if stopped else request["frames"]
        meta = dict(frame=self.frame, state={"column": self.frame}, stopped=stopped,
                    size=len(self.png), registers={"PC": 256}, sample={}, memory=[0]*64)
        self.stdout = io.BytesIO((json.dumps(meta)+chr(10)).encode()+self.png)


def retry_recording():
    with tempfile.TemporaryDirectory() as folder, map_editor.directory(folder) as fd:
        busy = Path(folder)/"busy.json"
        busy.write_bytes(b"keep")
        image = (fd, "a.png", b"pixels")
        try:
            workbench.publish([image, (fd, "busy.json", b"[]")])
        except FileExistsError:
            pass
        else:
            raise AssertionError("replaced an existing recording")
        assert busy.read_bytes() == b"keep" and list(Path(folder).iterdir()) == [busy]
        workbench.publish([image, (fd, "test.json", b"[]")])
        assert (Path(folder)/"a.png").read_bytes() == b"pixels"


def exercise(template, handler, name=None):
    with tempfile.TemporaryDirectory() as work, map_editor.ThreadingHTTPServer(("127.0.0.1", 0), handler) as http:
        game = Path(work).resolve()
        shutil.copytree(ROOT / "examples/pressure-plate-rom/templates" / template / "assets", game / "assets")
        if handler == StudioBrowser:
            http.session = workbench.build_tool(False)
        if handler == PlayerBrowser:
            (game/"tests").mkdir()
            http.session = workbench.Session(FrameFixture(), name)
        os.chdir(game)
        http.host = "127.0.0.1:" + str(http.server_port)
        http.key = secrets.token_urlsafe()
        http.lock = threading.Lock()
        http.finished = threading.Event()
        threading.Thread(target=http.serve_forever, daemon=True).start()
        try:
            args = [os.environ.get("CHROME_BIN", "google-chrome"), "--headless",
                    "--disable-gpu", "--no-first-run", "--disable-background-networking",
                    "--user-data-dir=" + str(game / "profile"), "http://" + http.host + "/#" + http.key]
            with subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as browser:
                try:
                    if not http.finished.wait(20) or not http.passed:
                        raise ValueError("Browser editor exercise failed")
                finally:
                    browser.terminate()
                    try:
                        browser.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        browser.kill()
            if handler == PlayerBrowser:
                if name:
                    steps = json.loads((game/"tests/crossing.json").read_bytes())
                    assert [s["frames"] for s in steps] == [1, 10]
                    for step in steps:
                        assert (game/"tests/golden"/(step["expect_screenshot"]+".png")).is_file()
                print("Verified recording checkpoints" if name else "Verified debugger breakpoint")
                return
            if template == "camera":
                print("Verified whole-pose painting, preview, undo and sheet switching")
                return
            if template == "relay":
                disk = json.loads((game/"assets/studio.json").read_bytes())
                assert disk["rooms"][-1]["spawn"] == [3, 10]
                print("Verified Studio pixel, room, connection and spawn editing")
                return
            hall = json.loads((game / "assets/rooms/hall.json").read_bytes())
            assert hall["objects"]["hero"] == [8, 9] and hall["rows"][9][8:10] == "34"
        finally:
            http.shutdown()
            os.chdir(ROOT)
    print("Verified editor paint, fill, history, object placement, room switch and save")


if __name__ == "__main__":
    retry_recording()
    exercise("dungeon", BrowserTest)
    exercise("camera", CharacterBrowser)
    exercise("relay", StudioBrowser)
    exercise("relay", PlayerBrowser)
    exercise("relay", PlayerBrowser, "crossing")
