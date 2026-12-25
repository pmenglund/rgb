"""Drive the shipping editor in Chrome against a disposable copy of the dungeon."""
# SPDX-License-Identifier: MIT
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import threading

import map_editor

ROOT = Path(__file__).resolve().parents[1]
TEST = b"""
ready.then(async () => {
  function check(ok, name) { if (!ok) throw Error(name); }
  function click(selector) { document.querySelector(selector).click(); }
  function key(key) { board.dispatchEvent(new KeyboardEvent("keydown", {key})); }
  click('#objects button[value="hero"]');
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


class BrowserTest(map_editor.Handler):
    def do_GET(self):
        if self.path in ("/passed", "/failed"):
            self.server.passed = self.path == "/passed"
            self.server.finished.set()
            return self.reply(200, "done")
        super().do_GET()

    def reply(self, status, body, mime="application/json"):
        if mime == "text/javascript":
            body += TEST
        super().reply(status, body, mime)


def main():
    with tempfile.TemporaryDirectory() as work, map_editor.ThreadingHTTPServer(("127.0.0.1", 0), BrowserTest) as http:
        game = Path(work).resolve()
        shutil.copytree(ROOT / "examples/pressure-plate-rom/templates/dungeon/assets", game / "assets")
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
            hall = json.loads((game / "assets/rooms/hall.json").read_bytes())
            assert hall["objects"]["hero"] == [8, 9] and hall["rows"][9][8:10] == "34"
        finally:
            http.shutdown()
            os.chdir(ROOT)
    print("Verified editor paint, fill, history, object placement, room switch and save")


if __name__ == "__main__":
    main()
