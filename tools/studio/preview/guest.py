"""Single-use, non-root offline RGB build in the Docker Desktop Linux VM."""
# SPDX-License-Identifier: MIT
import base64
import json
import os
from pathlib import Path
import socket
import subprocess
import sys

sys.path.insert(0, "/opt")
from game_inspection import package


def probe():
    assert os.getuid() == 65534
    assert not any(name.startswith(("OPENAI_", "AWS_", "SSH_")) for name in os.environ)
    # Docker Desktop may expose inactive kernel tunnel devices. No non-loopback
    # interface may be up, and the isolated namespace must have no IPv4 routes.
    assert len(Path("/proc/net/route").read_text().splitlines()) == 1
    for interface in Path("/sys/class/net").glob("*/flags"):
        if interface.parent.name != "lo":
            assert int(interface.read_text(), 16) & 1 == 0
    for path in ["/host/credential", "/dev/mock-rgb", "/var/run/docker.sock", "/run/host-services"]:
        assert not Path(path).exists()
    try:
        socket.create_connection(("127.0.0.1", 43319), 0.2)
    except OSError:
        pass
    else:
        raise RuntimeError("unexpected listener")
    for target in ["/opt/sentinel", "/host/source"]:
        try:
            Path(target).write_text("forbidden")
        except OSError:
            continue
        raise RuntimeError("unexpected write")


def build():
    files = json.loads(sys.stdin.buffer.read(4 << 20))
    if not isinstance(files, dict) or not 1 <= len(files) <= 256:
        raise ValueError("invalid build request")
    for rel, encoded in files.items():
        dest = Path(rel)
        if dest.is_absolute() or ".." in dest.parts or dest.suffix not in {".toml",".lock",".rs",".bin",".json",".png"}:
            raise ValueError("unsupported input")
        dest.parent.mkdir(parents=True,exist_ok=True)
        with dest.open("xb") as stream:
            stream.write(base64.b64decode(encoded,validate=True))
    Path("cargo").mkdir()
    Path("cargo/config.toml").write_bytes(Path("/opt/config.toml").read_bytes())
    os.chdir("examples/pressure-plate-rom")
    env = dict(os.environ, RUSTFLAGS="--cfg rgb_inspect --cfg rgb_inspect_named")
    subprocess.run(["cargo","gb","build"],env=env,stdout=subprocess.DEVNULL,check=True,timeout=90)
    rom = package(Path("target/pressure-plate.gb"),named=True)
    assert rom.stat().st_size==32768
    print(json.dumps({"rom":base64.b64encode(rom.read_bytes()).decode(),
                      "descriptor":base64.b64encode(rom.with_suffix(".inspect.json").read_bytes()).decode()}))


if __name__=="__main__":
    probe()
    if sys.argv[1] == "child":
        sys.exit()
    subprocess.run([sys.executable,"-I",__file__,"child"],check=True)
    if sys.argv[1] == "probe":
        print("isolated-v1")
    elif sys.argv[1] == "build":
        build()
