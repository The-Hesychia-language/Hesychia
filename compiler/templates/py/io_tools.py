"""Reading and writing files and streams."""

import sys
from collections.abc import Generator
from contextlib import contextmanager
from dataclasses import dataclass
from typing import TextIO


@dataclass
class IoError(Exception):
    """A file or a stream that cannot be used, and why."""

    path: str
    reason: str

    def __str__(self) -> str:
        return repr(self)


@contextmanager
def io_errors(path: str) -> Generator[None]:
    """Gives what the system refuses as an IoError."""
    try:
        yield
    except UnicodeDecodeError:
        reason = "not UTF-8 text"
        raise IoError(path=path, reason=reason) from None
    except OSError as e:
        reason = e.strerror or str(e)
        if isinstance(e, TimeoutError):
            reason = "timed out"
        raise IoError(path=path, reason=reason) from None
    except ValueError as e:
        # A zero byte in a name, or a file closed already.
        raise IoError(path=path, reason=str(e)) from None


def read(f: TextIO, end: str = "\n") -> str | None:
    """The text up to end, without it; None when nothing is left."""
    with io_errors(getattr(f, "name", "")):
        if end == "":
            return f.read() or None
        if end == "\n":
            line = f.readline()
            if line == "":
                return None
            if line.endswith("\n"):
                return line[:-1].removesuffix("\r")
            return line
        out = ""
        while not out.endswith(end):
            c = f.read(1)
            if c == "":
                return out if out else None
            out += c
        return out[:-len(end)]


def read_all(f: TextIO) -> str:
    """All the text that is left."""
    with io_errors(getattr(f, "name", "")):
        return f.read()


def read_bytes_until(
    f: TextIO, end: str = "\n", keep: bool = False
) -> bytearray:
    """The bytes up to end, which must come."""
    with io_errors(f.name):
        if end == "":
            return bytearray(f.buffer.read())
        mark = end.encode()
        out = bytearray()
        while not out.endswith(mark):
            c = f.buffer.read(1)
            if not c:
                reason = "the stream ended before the delimiter"
                raise IoError(path=f.name, reason=reason)
            out += c
        return out if keep else out[:-len(mark)]


def input(prompt: str = "") -> str:
    """Asks for a line on the terminal."""
    print(prompt, end="", flush=True)
    line = sys.stdin.readline()
    if line == "":
        raise IoError(path="<stdin>", reason="end of file")
    return line.rstrip("\n")


def flush(f: TextIO) -> None:
    """Writes what still waits."""
    with io_errors(f.name):
        f.flush()


def close(f: TextIO) -> None:
    """Closes a file."""
    with io_errors(f.name):
        f.close()


def sys_write(f: TextIO, data: bytearray) -> int:
    """Writes bytes, and says how many."""
    with io_errors(f.name):
        f.flush()
        count = f.buffer.write(data)
        f.buffer.flush()
        return count


def sys_read(f: TextIO, count: int) -> bytearray:
    """At most count bytes, none at the end."""
    with io_errors(f.name):
        return bytearray(f.buffer.read1(count))
