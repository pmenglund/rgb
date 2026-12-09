"""Check the Linux toolchain copy guard without building a compiler."""
from pathlib import Path
from tempfile import TemporaryDirectory

from export_toolchain import digest, verify


def rejected():
    try:
        verify(root, expected)
    except ValueError:
        return
    raise AssertionError("invalid toolchain export accepted")


with TemporaryDirectory() as tmp:
    root = Path(tmp)
    tools = [Path("llvm/bin") / name for name in ("llvm-nm", "llvm-size")]
    (root / "llvm/bin").mkdir(parents=True)
    for name in tools:
        (root / name).write_bytes(b"original")
    expected = {name: digest(root / name) for name in tools}
    verify(root, expected)
    for name in tools:
        (root / name).write_bytes(b"changed")
        rejected()
        (root / name).write_bytes(b"original")
    extra = root / "extra"
    extra.touch()
    rejected()
    extra.unlink()
    (root / tools[0]).unlink()
    (root / tools[0]).symlink_to(root / tools[1])
    rejected()
print("Rejected altered LLVM tools, an unexpected file and a symbolic link.")
