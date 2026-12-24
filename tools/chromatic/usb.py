"""macOS USB discovery, temporary Cart Clinic session and bounded serial I/O."""
# SPDX-License-Identifier: MIT
from contextlib import contextmanager
import fcntl
import io
import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import sys
import tempfile
import termios
import time
import tty
import zipfile
import zlib

from cartridge import Cartridge, digest
from inputs import open_regular, read_regular

IMAGE = "cart_clinic_260820.fs"
IMAGE_BYTES = 7180265
IMAGE_SHA = "38d8e6fd06b4ff2a73375e0956eb6fe00d169eb06ecd4f3c63acc983843dcd15"


def image():
    archive = Path(tempfile.gettempdir()) / "firmware/chromatic/cartclinic/v1.2.zip"
    # On macOS the updater and Python may have different temporary directories.
    if os.environ.get("RGB_CART_CLINIC"):
        path = Path(os.environ["RGB_CART_CLINIC"])
        data = read_regular(path, IMAGE_BYTES)
    else:
        if not archive.is_file():
            raise ValueError("Open Cart Clinic in ModRetro Updater or set RGB_CART_CLINIC to the v1.2 .fs file")
        with zipfile.ZipFile(io.BytesIO(read_regular(archive, 2 * IMAGE_BYTES))) as z:
            if z.namelist().count(IMAGE) != 1 or z.getinfo(IMAGE).file_size != IMAGE_BYTES:
                raise ValueError("Unexpected Cart Clinic archive")
            if z.getinfo(IMAGE).flag_bits & 1:
                raise ValueError("Encrypted Cart Clinic image")
            if z.getinfo(IMAGE).compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
                raise ValueError("Unsupported Cart Clinic compression")
            try:
                with z.open(IMAGE) as source:
                    data = source.read(IMAGE_BYTES + 1)
            except (EOFError, zlib.error, NotImplementedError) as error:
                raise ValueError("Cannot unpack Cart Clinic image") from error
    if digest(data) != IMAGE_SHA:
        raise ValueError("Unrecognized Cart Clinic image. Expected the pinned v1.2 image")
    return data


def loader():
    program = shutil.which("openFPGALoader")
    if not program:
        raise ValueError("Install openFPGALoader with brew install openfpgaloader")
    cables = subprocess.check_output([program, "--list-cables"], timeout=10, text=True)
    if not re.search(r"^gwu2x\s+0x33aa:0120(?:\s|$)", cables, re.M | re.I):
        raise ValueError("openFPGALoader lacks GWU2X support")
    return str(Path(program).resolve())


def ioreg(*args):
    return subprocess.check_output(["/usr/sbin/ioreg", "-w0", *args], text=True, timeout=5)


def pair(tree):
    # Match actual IOUSBHostDevice nodes, not identifiers in child interfaces.
    parents = {}
    found = {}
    for line in tree.splitlines():
        if "+-o " not in line:
            continue
        depth = line.index("+-o ")
        parent = parents.get(depth - 2)
        parents[depth] = line
        node = line[depth+4:].split("  <", 1)[0]
        if "<class IOUSBHostDevice," not in line:
            continue
        if node.startswith(("GWU2X@", "Chromatic - Player ")):
            key = "jtag" if node.startswith("GWU2X@") else "player"
            if key in found:
                raise ValueError("Connect only one Chromatic and one GWU2X adapter")
            found[key] = (parent, node)
    if set(found) != {"jtag", "player"}:
        raise ValueError("Connect one powered-on Chromatic by USB-C")
    hub, name = found["player"]
    if not hub or hub != found["jtag"][0] or not name.startswith("Chromatic - Player 01@"):
        raise ValueError("Expected Player 01 and its GWU2X adapter on the same hub")
    return found["jtag"][1], name


def check_node(tree, vendor, product):
    root = tree.split("<class IOUSBHostInterface,", 1)[0]
    if tree.count("<class IOUSBHostDevice,") != 1:
        raise ValueError("Ambiguous USB device")
    for key, value in (("idVendor", vendor), ("idProduct", product)):
        if not re.search(rf'"{key}" = {value}$', root, re.M):
            raise ValueError(f"Unexpected USB {key}")


def discover():
    if sys.platform != "darwin":
        raise ValueError("Live cartridge access requires macOS")
    nodes = pair(ioreg("-p", "IOUSB"))
    check_node(ioreg("-r", "-n", "GWU2X", "-l"), 0x33AA, 0x0120)
    tree = ioreg("-r", "-n", "Chromatic - Player 01", "-l")
    check_node(tree, 0x374E, 0x0101)
    ports = re.findall(r'"IOCalloutDevice" = "(/dev/cu\.usbmodem[0-9A-Za-z]+)"', tree)
    if len(ports) != 1 or not Path(ports[0]).is_char_device():
        raise ValueError("Missing unique Chromatic serial port")
    return nodes, ports[0]


def exchange(fd, request):
    # One deadline covers both directions, including partial writes.
    deadline = time.monotonic() + 3
    outgoing = memoryview(request)
    incoming = bytearray()
    while len(incoming) < len(request):
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("Cart Clinic timed out")
        ready, writable, _ = select.select([] if outgoing else [fd], [fd] if outgoing else [], [], remaining)
        if writable:
            n = os.write(fd, outgoing)
            if not n:
                raise IOError("Serial write failed")
            outgoing = outgoing[n:]
        if ready:
            buf = os.read(fd, len(request) - len(incoming))
            if not buf:
                raise IOError("Chromatic disconnected")
            incoming.extend(buf)
    return bytes(incoming)


@contextmanager
def serial(port):
    fd = os.open(port, os.O_RDWR | os.O_NONBLOCK | os.O_NOCTTY | os.O_NOFOLLOW)
    try:
        fcntl.ioctl(fd, termios.TIOCEXCL)
        tty.setraw(fd)
        params = termios.tcgetattr(fd)
        params[2] = termios.CS8 | termios.CREAD | termios.CLOCAL
        params[4] = params[5] = termios.B115200
        termios.tcsetattr(fd, termios.TCSANOW, params)
        termios.tcflush(fd, termios.TCIFLUSH)
        yield Cartridge(lambda data: exchange(fd, data))
    finally:
        os.close(fd)


def wait_for_device(expected):
    for _ in range(20):
        time.sleep(0.5)
        try:
            nodes, port = discover()
        except ValueError:
            continue
        if nodes != expected:
            raise IOError("Chromatic USB location changed during session")
        return port
    raise TimeoutError("Player 01 did not reappear on its original hub")


@contextmanager
def session():
    program = loader()
    payload = image()
    lock = Path.home() / "Library/Caches/rgb-chromatic.lock"
    with open_regular(lock, "ab") as handle, tempfile.TemporaryDirectory() as tmp:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise IOError("Another RGB cartridge operation is running") from error
        path = Path(tmp) / IMAGE
        path.write_bytes(payload)
        nodes, _ = discover()
        command = [program, "--cable", "gwu2x"]
        failure = None
        try:
            subprocess.run(command + ["--write-sram", str(path)], check=True, timeout=45,
                           stdout=sys.stderr)
            time.sleep(1)
            with serial(wait_for_device(nodes)) as cart:
                yield cart
        except (Exception, KeyboardInterrupt) as error:
            failure = str(error) or type(error).__name__
            raise
        finally:
            try:
                if pair(ioreg("-p", "IOUSB")) != nodes:
                    raise IOError("Player or adapter moved")
                subprocess.run(command + ["--reset"], check=True, timeout=20, stdout=sys.stderr)
                wait_for_device(nodes)
            except (Exception, KeyboardInterrupt) as error:
                reason = str(error) or type(error).__name__
                warning = f"Could not confirm FPGA reset ({reason}). Power-cycle the Chromatic."
                if failure:
                    warning = f"{failure}. {warning}"
                raise IOError(warning) from error
