"""Host-only setup and launcher tests with a disposable, space-containing home."""
from hashlib import sha256
import io
import json
import tarfile
import os
import runpy
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import development
import map_editor
import prebuilt

ROOT = Path(__file__).resolve().parents[1]
LOCK = json.loads((ROOT / "reference/rust-target.json").read_text())
HOST = "x86_64-unknown-linux-gnu"


def executable(path, body):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("#!/bin/sh\n" + body + "\n")
    path.chmod(0o700)


def installation(home):
    """Minimal toolchain that exercises the real pin and checksum checks."""
    base = home / ".local/share/rgb/sm83"
    build = base / "rust-z80/build" / HOST
    stage = build / "stage1"
    executable(home / "rustc", f"""if [ "$1" = --version ]; then echo rustc 1.100.1; else echo 'host: {HOST}'; fi""")
    library = stage / "lib/rustlib" / LOCK["target"] / "lib"
    library.mkdir(parents=True)
    (library / "libcore-test.rlib").touch()
    compiler = stage / "bin/rustc"
    executable(compiler, f"""if [ "$1" = -vV ]; then
    echo 'host: {HOST}'
    echo 'commit-hash: {LOCK["rust"]["commit"]}'
else
    echo {shlex.quote(str(stage))}
fi""")
    (stage / "rgb-toolchain.json").write_text(json.dumps(dict(
        rust=LOCK["rust"]["commit"], llvm=LOCK["llvm"]["commit"],
        checksums=f"{sha256(compiler.read_bytes()).hexdigest()}  bin/rustc\n")))
    for name in ("llvm-nm", "llvm-size"):
        executable(build / "llvm/bin" / name, "exit 0")
    executable(base / "packager/bin/cargo-gb", "exit 0")
    revision = LOCK["rust_gb"]["commit"]
    (base / "packager/.crates2.json").write_text(json.dumps(
        {"installs": {f"cargo-gb 0.2.0 (git+test#{revision})": {"bins": ["cargo-gb"]}}}))
    executable(home / "cargo", 'case "$1" in --version) echo cargo 1.100.1 ;; metadata|fetch) exit 0 ;; *) exit 1 ;; esac')
    return base


class DeveloperTools(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="RGB home ")
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name).resolve()
        self.base = installation(self.home)
        self.env = dict(HOME=str(self.home), PATH=f"{self.home}:{os.environ['PATH']}")
        self.env["RGB_POCKET_APP"] = str(self.home / "Pocket.app")
        executable(self.home / "Pocket.app/Contents/MacOS/RGBPocket", "exit 0")
        executable(self.base / "emulator/bin/python", "echo 2.9.0 2.5.5 0.9.17 2.32.10")
        executable(self.base / "emulator/bin/python3", "echo 3.13.0")

    def rgb(self, *args, success=True):
        result = subprocess.run([ROOT / "tools/rgb-legacy", *args], cwd=self.home, env=self.env,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0 if success else 1, result.stdout + result.stderr)
        return result.stdout

    def test_project_commands_are_explicit(self):
        for action in ("play", "build"):
            self.rgb(action, success=False)
        (self.home / ".rgb-project").write_text("rgb-starter-v1\n")
        executable(self.home / "play", 'printf "%s" "$*" > "$HOME/args"')
        self.rgb("load", "--dry-run", success=False)
        self.assertFalse((self.home / "args").exists())
        self.rgb("build")
        self.assertEqual((self.home / "args").read_text(), "--build-only")
        self.rgb("play", "--inspect", "--pyboy")
        self.assertEqual((self.home / "args").read_text(), "--pyboy --inspect")
        (self.home / "target").symlink_to(self.home)
        (self.home / "cartridge.gb").write_bytes(b"invalid")
        self.rgb("load", "--dry-run", success=False)
        (self.home / ".rgb-project").write_text("../another/folder")
        self.rgb("build", success=False)

    def test_minimum_game_toolchain_is_accepted(self):
        for name in ("rustc", "cargo"):
            tool = self.home / name
            executable(tool, f"echo {name} 1.89.0")
            self.assertEqual(development.rust_version(ROOT, tool), f"{name} 1.89.0")

    def test_old_host_tools_fail_before_setup(self):
        executable(self.home / "cargo", "echo cargo 1.88.0")
        status = json.loads(self.rgb("doctor", "--json", success=False))
        self.assertIn("1.89", status["checks"]["cargo"]["detail"])
        self.rgb("setup", "--offline", success=False)

    def test_setup_reuses_tools_offline(self):
        for _ in range(2):
            self.assertIn("Ready to build", self.rgb("setup", "--offline", "--pyboy"))
        status = json.loads(self.rgb("doctor", "--json"))
        self.assertTrue(status["ready"])
        self.assertIn(str(self.base), status["checks"]["SM83"]["detail"])
        self.assertNotIn("USB", status["checks"])

    def test_reject_changed_inputs_and_preserve_files(self):
        rustc = self.base / "rust-z80/build" / HOST / "stage1/bin/rustc"
        rustc.write_text(rustc.read_text() + "# changed\n")
        contents = rustc.read_bytes()
        status = json.loads(self.rgb("doctor", "--json", success=False))
        self.assertFalse(status["checks"]["SM83"]["ok"])
        self.rgb("setup", "--offline", success=False)
        self.assertEqual(rustc.read_bytes(), contents)

    def test_separate_record_survives_local_metadata_replacement(self):
        self.rgb("setup", "--offline", "--pyboy")
        stage = self.base / "rust-z80/build" / HOST / "stage1"
        rustc = stage / "bin/rustc"
        rustc.write_text(rustc.read_text() + "# changed\n")
        manifest = stage / "rgb-toolchain.json"
        record = json.loads(manifest.read_text())
        record["checksums"] = f"{sha256(rustc.read_bytes()).hexdigest()}  bin/rustc\n"
        manifest.write_text(json.dumps(record))
        self.rgb("doctor", "--json", success=False)
        self.rgb("setup", "--offline", success=False)

    def test_untrusted_managed_directories(self):
        packager = self.base / "packager"
        packager.chmod(0o777)
        self.rgb("doctor", "--json", success=False)
        packager.chmod(0o700)
        moved = packager.rename(self.home / "other")
        packager.symlink_to(moved)
        self.rgb("setup", "--offline", success=False)

    def test_wrong_packager_missing_llvm_and_explicit_python(self):
        (self.base / "packager/.crates2.json").write_text('{"installs":{}}')
        self.env.update(RGB_EMULATOR_PYTHON=str(self.home / "absent"), RGB_LLVM_BIN=str(self.home))
        status = json.loads(self.rgb("doctor", "--json", "--pyboy", success=False))
        for key in ("SM83", "LLVM", "PyBoy"):
            self.assertFalse(status["checks"][key]["ok"])

    def test_offline_missing_compiler_no_download(self):
        (self.base / "rust-z80").rename(self.base / "previous")
        self.rgb("setup", "--offline", success=False)
        self.assertFalse((self.base / "rust-z80").exists())

    def test_editor_rejects_symlinked_room_and_parent(self):
        assets = self.home / "assets"
        rooms = assets / "rooms"
        rooms.mkdir(parents=True)
        (assets / "tiles.png").write_bytes(b"image")
        original = self.home / "original"
        original.write_text(json.dumps(dict(rows=["1" * 20] * 18)))
        room = rooms / "start.json"
        room.write_bytes(original.read_bytes())
        previous = os.getcwd()
        self.addCleanup(os.chdir, previous)
        os.chdir(self.home)
        doc = map_editor.snapshot()["rooms"][0]
        room.unlink()
        room.symlink_to(original)
        with self.assertRaises(OSError):
            map_editor.save(doc)
        other = rooms.rename(self.home / "other")
        rooms.symlink_to(other)
        with self.assertRaises(OSError):
            map_editor.snapshot()
        self.assertTrue(room.is_symlink())
        self.assertEqual(sha256(original.read_bytes()).hexdigest(), doc["revision"])

    def test_source_release_is_repeatable_and_excludes_native_artifacts(self):
        package = runpy.run_path(str(ROOT / "tools/package-rgb.py"))
        for name in ("first", "second"):
            package["source"](self.home / name)
        archive = self.home / "first/rgb-source.tar.gz"
        self.assertEqual(archive.read_bytes(), (self.home / "second/rgb-source.tar.gz").read_bytes())
        with tarfile.open(archive) as tar:
            info = json.load(tar.extractfile("rgb/bundle.json"))
            self.assertEqual(info["host"], "source")
            allowed = set(package["inputs"](True)) | {
                "README.md", "install.py", "tools/new-game.rs", "crates/xtask/src/starter.rs"}
            self.assertEqual(set(info["files"]), allowed)
            self.assertEqual({m.name for m in tar if not m.isdir()},
                             {"rgb/" + n for n in allowed} | {"rgb/bundle.json"})
            for name, checksum in info["files"].items():
                self.assertFalse(name.startswith("bin/") or name.endswith((".gb", ".gbc", ".ram", ".sav")))
                data = tar.extractfile("rgb/" + name).read()
                self.assertEqual(sha256(data).hexdigest(), checksum)

    def test_package_publication_never_overwrites_archives_or_links(self):
        publish = runpy.run_path(str(ROOT / "tools/package-rgb.py"))["publish"]
        source = self.home / "inputs"
        source.mkdir()
        original = source / "file"
        original.write_text("keep")
        archive = self.home / "test.tar.gz"
        archive.symlink_to(original)
        with self.assertRaises(FileExistsError):
            publish(source, archive)
        self.assertEqual(original.read_text(), "keep")
        archive.unlink()
        publish(source, archive)
        with self.assertRaises(FileExistsError):
            publish(source, archive)
        linked = self.home / "linked"
        linked.symlink_to(source)
        with self.assertRaises(ValueError):
            publish(source, linked / "out.tar.gz")
        source.chmod(0o777)
        with self.assertRaises(ValueError):
            publish(source, source / "out.tar.gz")

    def test_bundle_has_pocket_build_inputs_and_omits_local_outputs(self):
        inputs = runpy.run_path(str(ROOT / "tools/package-rgb.py"))["inputs"]
        mac = set(inputs(True))
        self.assertTrue({"pocket/session/build.rs", "Cargo.lock", "Cargo.toml",
                         "reference/rgb-pocket.json", "pocket/ffi/include/RGBPocket.h"} <= mac)
        self.assertTrue(set(inputs(False)) < mac)
        for name in mac:
            self.assertTrue((ROOT / name).is_file(), name)
            self.assertFalse({"target", "games", ".git"} & set(Path(name).parts))
            self.assertNotIn(Path(name).suffix, (".gb", ".gbc", ".sav"))

    def test_installer_verifies_before_publishing_and_preserves_existing_commands(self):
        root = self.home / "unpacked"
        (root / "tools").mkdir(parents=True)
        script = root / "install.py"
        shutil.copy(ROOT / "tools/install-rgb.py", script)
        entry = root / "tools/rgb"
        executable(entry, "exit 0")
        hashes = {"tools/rgb": sha256(entry.read_bytes()).hexdigest()}
        (root / "bundle.json").write_text(json.dumps(dict(host=HOST, files=hashes)))
        install = runpy.run_path(str(script))["install"]
        link = self.home / ".local/bin/rgb"
        with patch.dict(os.environ, self.env, clear=True), patch("platform.machine", return_value="x86_64"), \
                patch("platform.system", return_value="Linux"):
            executable(entry, "exit 1")
            with self.assertRaisesRegex(ValueError, "Checksum mismatch"):
                install()
            self.assertFalse(os.path.lexists(link))
            executable(entry, "exit 0")
            install()
            self.assertEqual(link.read_bytes(), entry.read_bytes())
            with self.assertRaisesRegex(ValueError, "Refusing to replace"):
                install()

    def test_setup_checks_bundled_packager_before_install(self):
        root = self.home / "bundle"
        (root / "tools").mkdir(parents=True)
        for name in ("target-env.sh", "managed_tools.py", "check-target-toolchain.sh"):
            shutil.copyfile(ROOT / "tools" / name, root / "tools" / name)
        (root / "reference").symlink_to(ROOT / "reference")
        for item in ("bin", ".crates2.json"):
            (self.base / "packager" / item).rename(root / item)
        (self.base / "packager").rmdir()
        files = {name: sha256((root / name).read_bytes()).hexdigest()
                 for name in ("bin/cargo-gb", ".crates2.json")}
        record = root / "bundle.json"
        with patch.dict(os.environ, self.env, clear=True):
            for change in (dict(host="wrong", files=files),
                           dict(host=HOST, files=dict(files, **{"bin/cargo-gb": "invalid"}))):
                record.write_text(json.dumps(change))
                with self.assertRaises(ValueError):
                    development.setup(root, LOCK, False, True)
                self.assertFalse((self.base / "packager").exists())
            record.write_text(json.dumps(dict(host=HOST, files=files)))
            development.setup(root, LOCK, False, True)
            self.assertTrue((self.base / "packager/bin/cargo-gb").is_file())

    def test_fresh_install_uses_pins_and_recovers_from_failed_fetch(self):
        # Keep a local fixture for each artifact. No network, compiler or device.
        tools = self.base.rename(self.home / "fixtures")
        for name in ("cmake", "ninja", "cc", "c++"):
            executable(self.home / name, "exit 0")
        executable(self.home / "git", """echo "$@" >> "$HOME/log"
case "$1" in
    init) mkdir "$3" ;;
    -C) if [ "$3" = fetch ] && [ ! -e "$HOME/online" ]; then exit 1; fi ;;
esac""")
        executable(self.home / "cargo", """echo "$@" >> "$HOME/log"
if [ "$1" = --version ]; then echo cargo 1.100.1; fi
if [ "$1" = install ]; then cp -R "$HOME/fixtures/packager" "$4"; fi""")
        executable(self.home / "python3.13", """echo "$@" >> "$HOME/log"
cp -R "$HOME/fixtures/emulator/bin" "$3/" """)
        executable(tools / "emulator/bin/python", 'echo "$@" >> "$HOME/log"\necho 2.9.0 2.5.5 0.9.17 2.32.10')
        # Substitute only the expensive compiler build and keep the actual checker.
        root = self.home / "checkout"
        (root / "tools").mkdir(parents=True)
        for name in ("target-env.sh", "managed_tools.py", "check-target-toolchain.sh", "emulator-requirements.txt"):
            shutil.copyfile(ROOT / "tools" / name, root / "tools" / name)
        (root / "reference").symlink_to(ROOT / "reference")
        executable(root / "tools/build-sm83-toolchain.sh", 'cp -R "$HOME/fixtures/rust-z80/build" "$1/"')
        with patch.dict(os.environ, self.env, clear=True):
            with self.assertRaises(subprocess.CalledProcessError):
                development.setup(root, LOCK, True, False, from_source=True)
            self.assertFalse((self.base / "rust-z80").exists())
            (self.home / "online").touch()
            development.setup(root, LOCK, True, False, from_source=True)
        commands = (self.home / "log").read_text()
        self.assertIn(LOCK["rust"]["commit"], commands)
        self.assertIn("--rev " + LOCK["rust_gb"]["commit"], commands)
        self.assertIn("fetch --locked --manifest-path tools/rom/Cargo.toml", commands)
        self.assertIn("pip install --require-hashes --only-binary=:all:", commands)
        self.assertFalse((self.base / "emulator/.rgb-installing").exists())

    def archive(self, extra=None, *, wrong_host=False, missing=False):
        src = self.base / "rust-z80"
        fixture = self.home / "toolchain"
        if src.exists():
            src.rename(fixture)
        stage = fixture / "build" / HOST / "stage1"
        compiler = stage / "bin/rustc"
        executable(compiler, f'''if [ "$1" = -vV ]; then
    echo 'host: {"wrong" if wrong_host else HOST}'
    echo 'commit-hash: {LOCK["rust"]["commit"]}'
else
    (cd "$(dirname "$0")/.." && pwd -P)
fi''')
        record = stage / "rgb-toolchain.json"
        data = json.loads(record.read_text())
        data["checksums"] = f"{sha256(compiler.read_bytes()).hexdigest()}  bin/rustc\n"
        record.write_text(json.dumps(data))
        archive = self.home / "download"
        with tarfile.open(archive, "w:gz") as files:
            for path in fixture.rglob("*"):
                if not path.is_file() or (missing and path.name == "llvm-size"):
                    continue
                info = tarfile.TarInfo("rust-z80/" + str(path.relative_to(fixture)))
                info.mode = 0o755 if os.access(path, os.X_OK) else 0o644
                info.size = path.stat().st_size
                with path.open("rb") as src:
                    files.addfile(info, src)
            for name in ("rust/COPYRIGHT", "rust/LICENSE-APACHE", "rust/LICENSE-MIT", "llvm/LICENSE.TXT",
                         "llvm/compiler-rt/lib/builtins/sm83/LICENSE"):
                info = tarfile.TarInfo("notices/" + name)
                info.size = 3
                files.addfile(info, io.BytesIO(b"abc"))
            if extra:
                files.addfile(extra)
        pins = json.loads((ROOT / "reference/prebuilt.json").read_text())
        pins[HOST].update(bytes=archive.stat().st_size, sha256=sha256(archive.read_bytes()).hexdigest())
        reference = self.home / "reference"
        reference.mkdir(exist_ok=True)
        (reference / "prebuilt.json").write_text(json.dumps(pins))
        return archive, self.base / "downloads" / pins[HOST]["file"]

    def test_prebuilt_pins_match_target_and_ci(self):
        pins = json.loads((ROOT / "reference/prebuilt.json").read_text())
        cache = json.loads((ROOT / "reference/pocket-compiler.json").read_text())
        for name in ("rust", "llvm"):
            self.assertEqual(pins[name], LOCK[name]["commit"])
        self.assertEqual(pins[HOST]["sha256"], cache["archive_sha256"])
        for host in development.HOSTS:
            self.assertRegex(pins[host]["sha256"], "^[0-9a-f]{64}$")
            self.assertRegex(pins[host]["release"], "^[a-z0-9-]+$")

    def test_download_and_offline_compiler(self):
        archive, cache = self.archive()
        with patch.object(prebuilt, "download", side_effect=lambda _, dest: shutil.copyfile(archive, dest)) as fetch:
            (self.home / "tools").symlink_to(ROOT / "tools")
            shutil.copyfile(ROOT / "reference/rust-target.json", self.home / "reference/rust-target.json")
            with patch.dict(os.environ, self.env, clear=True):
                development.setup(self.home, LOCK, True, False)
            src = self.base / "rust-z80"
            self.assertEqual((src / "notices/rust/COPYRIGHT").read_bytes(), b"abc")
            self.assertEqual(cache.read_bytes(), archive.read_bytes())
            src.rename(self.home / "first")
            prebuilt.install(self.home, self.base, HOST, LOCK, True)
            self.assertEqual(fetch.call_count, 1)
        self.assertIn("Ready to build", self.rgb("setup", "--offline", "--pyboy"))

    def test_download_rejects_corruption_before_extraction(self):
        archive, cache = self.archive()
        with patch.object(prebuilt, "download", side_effect=lambda _, dest: dest.write_bytes(
                bytes(archive.stat().st_size))), patch.object(prebuilt, "unpack") as unpack:
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                prebuilt.install(self.home, self.base, HOST, LOCK, False)
            unpack.assert_not_called()
            self.assertFalse(cache.exists())
            self.assertFalse((self.base / "rust-z80").exists())
        cache.symlink_to(archive)
        with self.assertRaises(ValueError):
            prebuilt.install(self.home, self.base, HOST, LOCK, True)

    def test_bad_archives_do_not_publish(self):
        options = [dict(wrong_host=True), dict(missing=True)]
        for name, kind in (("notices/../../escape", tarfile.REGTYPE), ("/absolute", tarfile.REGTYPE),
                           ("notices/link", tarfile.SYMTYPE), ("notices/hardlink", tarfile.LNKTYPE),
                           ("notices/fifo", tarfile.FIFOTYPE), ("rust-z80/random", tarfile.REGTYPE)):
            entry = tarfile.TarInfo(name)
            entry.type = kind
            entry.linkname = "outside"
            options.append(dict(extra=entry))
        for case in options:
            archive, cache = self.archive(**case)
            cache.parent.mkdir(exist_ok=True)
            shutil.copyfile(archive, cache)
            with self.assertRaises(ValueError):
                prebuilt.install(self.home, self.base, HOST, LOCK, True)
            self.assertFalse((self.base / "rust-z80").exists())
            self.assertFalse((self.base / "escape").exists())

    def test_project_rejects_invalid_records(self):
        (self.home / ".rgb-project").write_text("rgb-starter-v2\n")
        executable(self.home / "play", 'touch "$HOME/launched"')
        folder = self.home / "target/cartridge"
        folder.mkdir(parents=True)
        record = folder / "build.json"
        record.write_text("{}")
        self.rgb("load", "--dry-run", success=False)
        (self.home / "rgb.toml").write_text("[game]\n")
        record.write_text('{"file":"a.gb","file":"b.gb"}')
        self.rgb("load", "--dry-run", success=False)
        record.unlink()
        record.symlink_to(self.home / "rgb.toml")
        self.rgb("load", "--dry-run", success=False)
        self.assertFalse((self.home / "launched").exists())

    def test_system_python_suffices_without_pyboy(self):
        (self.base / "emulator").rename(self.home / "saved")
        # Supply a minimal PATH with the system Python only, even on 3.13 hosts.
        for name in ("sh", "sed", "jq", "grep", "dirname", "shasum"):
            (self.home / name).symlink_to(shutil.which(name))
        executable(self.home / "python3", 'echo 3.9.6')
        with patch.dict(os.environ, dict(self.env, PATH=str(self.home)), clear=True), \
                patch.object(sys, "platform", "darwin"):
            checks = development.diagnose(ROOT, LOCK, False)
        self.assertNotIn("Artwork", checks)
        self.assertTrue(checks["Cargo cache"]["ok"])
        self.assertFalse(checks["PyBoy"]["required"])

    def test_wrong_emulator_dependency(self):
        python = self.home / "custom-python"
        executable(python, "echo 2.9.0 2.5.4 0.9.17 2.32.10")
        self.env["RGB_EMULATOR_PYTHON"] = str(python)
        checks = json.loads(self.rgb("doctor", "--json", "--pyboy", success=False))["checks"]
        self.assertIn("numpy 2.5.4", checks["PyBoy"]["detail"])

    def test_mac_managed_pocket_upgrade_preserves_old_app(self):
        legacy = self.base / "RGBPocket.app/Contents/MacOS/RGBPocket"
        current = self.base / "RGBPocket-v2.app/Contents/MacOS/RGBPocket"
        executable(legacy, "exit 0")
        self.env.pop("RGB_POCKET_APP")
        with patch.dict(os.environ, self.env, clear=True), patch.object(sys, "platform", "darwin"):
            self.assertFalse(development.diagnose(ROOT, LOCK, False)["RGB Pocket"]["ok"])
            development.managed_tools.check(record=True)
            receipt = self.home / ".config/rgb/sm83.json"
            before = receipt.read_bytes()
            executable(current, "exit 0")
            with self.assertRaises(ValueError):
                development.managed_tools.check()
            development.managed_tools.check_pocket(self.base, record=True)
            development.managed_tools.check(record=True)
            self.assertEqual(before, receipt.read_bytes())
            self.assertEqual(Path(development.target_environment(ROOT)["RGB_POCKET_APP"]), current.parents[2])
            self.assertTrue(development.diagnose(ROOT, LOCK, False)["RGB Pocket"]["ok"])
            self.assertTrue(legacy.exists())
            current.write_text("changed")
            with self.assertRaises(ValueError):
                development.managed_tools.check()

    def test_mac_optional_pyboy(self):
        with patch.dict(os.environ, dict(self.env, RGB_EMULATOR_PYTHON="/missing"), clear=True), \
                patch.object(sys, "platform", "darwin"):
            status = development.diagnose(ROOT, LOCK, False)
        self.assertFalse(status["PyBoy"]["ok"])
        self.assertFalse(status["PyBoy"]["required"])
        self.assertTrue(status["RGB Pocket"]["ok"])


if __name__ == "__main__":
    unittest.main()
