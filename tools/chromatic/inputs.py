"""Bounded local reads for ROMs, backups and Cart Clinic."""
# SPDX-License-Identifier: MIT
from contextlib import contextmanager
import errno
import os
import stat


@contextmanager
def open_regular(path, mode):
    # As in Pocket, validate the open descriptor. A path checked before open
    # can change to a symlink or a blocking FIFO before the read.
    def opener(name, flags):
        return os.open(name, flags | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_NOCTTY, 0o600)

    try:
        file = open(path, mode, opener=opener)
    except OSError as error:
        if error.errno == errno.ELOOP:
            raise ValueError(f"Refusing a symbolic link at {str(path)!r}") from error
        raise
    with file as stream:
        if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
            raise ValueError(f"Expected a regular file at {str(path)!r}")
        yield stream


def read_regular(path, maximum):
    with open_regular(path, "rb") as stream:
        fd = stream.fileno()
        before = os.fstat(fd)
        if before.st_size > maximum:
            raise ValueError(f"Input exceeds {maximum} bytes")
        data = stream.read(maximum + 1)
        after = os.fstat(fd)
        if (len(data) != before.st_size or after.st_size != before.st_size
                or after.st_mtime_ns != before.st_mtime_ns):
            raise ValueError(f"File changed while reading {str(path)!r}")
        return data
