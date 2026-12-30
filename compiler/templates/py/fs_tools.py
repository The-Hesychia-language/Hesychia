"""Files and folders."""

import glob
import os
import re
import shutil
import tempfile
from dataclasses import dataclass
from enum import Enum
from typing import Any, TextIO

from std.csv_tools import CsvError, decode, read_as, write_as
from std.io_tools import IoError, io_errors
from std.json_tools import JsonError, parse, to_text
from std.toml_tools import TomlError
from std.toml_tools import parse as parse_toml
from std.toml_tools import to_text as toml_text
from std.yaml_tools import YamlError
from std.yaml_tools import parse as parse_yaml
from std.yaml_tools import to_text as yaml_text


class Kind(Enum):
    """What stands at a path."""

    File = 1
    Dir = 2
    Link = 3

    def __repr__(self) -> str:
        return str(self)


class Mode(Enum):
    """How open opens a file; Create refuses a path already taken."""

    Read = "r"
    Write = "w"
    Append = "a"
    Create = "x"


@dataclass
class Stat:
    """What the file system knows of a file, dates in seconds."""

    size: int
    kind: Kind
    modified: float
    accessed: float
    changed: float | None
    created: float | None
    mode: int | None


class Temp:
    """A file or a folder removed when nothing holds it any more."""

    def __init__(self, at: str) -> None:
        self.at = at

    def path(self) -> str:
        return self.at

    def __del__(self) -> None:
        if os.path.isdir(self.at):
            shutil.rmtree(self.at, ignore_errors=True)
        elif os.path.exists(self.at):
            os.remove(self.at)


def open(path: str, mode: Mode = Mode.Read) -> TextIO:
    """Opens a text file, its line breaks kept as they are."""
    with io_errors(path):
        return os.fdopen(
            os.open(path, FLAGS[mode], 0o666),
            "w" if mode == Mode.Create else mode.value,
            encoding="utf-8",
            newline="",
        )


FLAGS = {
    Mode.Read: os.O_RDONLY,
    Mode.Write: os.O_WRONLY | os.O_CREAT | os.O_TRUNC,
    Mode.Append: os.O_WRONLY | os.O_CREAT | os.O_APPEND,
    Mode.Create: os.O_WRONLY | os.O_CREAT | os.O_EXCL,
}


def kind(path: str, wanted: Kind) -> bool:
    """Whether a file, a folder or a link stands at path."""
    if os.path.islink(path):
        return wanted == Kind.Link
    if os.path.isdir(path):
        return wanted == Kind.Dir
    return wanted == Kind.File and os.path.isfile(path)


def extension(path: str, ext: str) -> bool:
    """Whether the name ends with this extension, in any case."""
    return path.lower().endswith("." + ext.lower().lstrip("."))


def join(path: str, name: str) -> str:
    """The path of name in the folder path."""
    if path == "" or os.path.isabs(name):
        return name
    if name == "" or path.endswith("/"):
        return path + name
    return f"{path}/{name}"


def name(path: str) -> str:
    """The last name of a path."""
    return os.path.basename(path.rstrip("/"))


def stem(path: str) -> str:
    """The last name of a path, without its extension."""
    return os.path.splitext(name(path))[0]


def parent(path: str) -> str:
    """The folder that holds a path, "." for a name alone."""
    return os.path.dirname(path.rstrip("/")) or (
        "/" if path.startswith("/") else "."
    )


def list_dir(path: str) -> list[str]:
    """The paths of what a folder holds."""
    with io_errors(path):
        return [join(path, each) for each in os.listdir(path)]


def find(pattern: str) -> list[str]:
    """The paths that match a pattern such as logs/**/*.txt."""
    found = glob.glob(pattern, recursive=True)
    return sorted({each.rstrip("/") or "/" for each in found})


def make_dir(path: str, parents: bool = False, mode: int = 0o755) -> None:
    """Creates a folder, with parents those missing above it too."""
    with io_errors(path):
        if parents:
            os.makedirs(path, mode, exist_ok=True)
        else:
            os.mkdir(path, mode)


def rename(old: str, new: str) -> None:
    """Moves a file, over the one already there."""
    with io_errors(old):
        os.replace(old, new)


def remove(path: str, recursive: bool = False) -> None:
    """Removes a file, or a folder: with all it holds if recursive."""
    with io_errors(path):
        if os.path.isdir(path) and not os.path.islink(path):
            if recursive:
                shutil.rmtree(path)
            else:
                os.rmdir(path)
        else:
            os.remove(path)


def copy(
    source: str,
    dest: str,
    recursive: bool = False,
    overwrite: bool = False,
) -> None:
    """Copies a file, or a folder with all it holds if recursive."""
    if os.path.exists(dest) and not overwrite:
        raise IoError(path=dest, reason="already exists")
    with io_errors(source):
        if not os.path.isdir(source):
            shutil.copy(source, dest)
        elif recursive:
            shutil.copytree(source, dest, dirs_exist_ok=overwrite)
        else:
            reason = "a folder: copy it with `recursive=True`"
            raise IoError(path=source, reason=reason)


def read_bytes(path: str, limit: int | None = None) -> bytearray:
    """The whole content of a file, refused over limit bytes."""
    with io_errors(path):
        with os.fdopen(os.open(path, os.O_RDONLY), "rb") as f:
            data = bytearray(f.read(-1 if limit is None else limit + 1))
    if limit is not None and len(data) > limit:
        reason = f"larger than the limit of {limit} bytes"
        raise IoError(path=path, reason=reason)
    return data


def write_bytes(
    path: str,
    bytes: bytearray,
    atomic: bool = True,
    overwrite: bool = True,
) -> None:
    """Writes a whole file: atomic, it is never seen half written."""
    if not overwrite and os.path.lexists(path):
        raise IoError(path=path, reason="already exists")
    with io_errors(path):
        target = os.path.realpath(path)
        at = target
        if atomic:
            folder, base = os.path.split(target)
            at = os.path.join(folder, f".{base}.{os.getpid()}.tmp")
        flags = os.O_WRONLY | os.O_CREAT | os.O_TRUNC
        with os.fdopen(os.open(at, flags, 0o666), "wb") as f:
            f.write(bytes)
        if atomic:
            if os.path.exists(target):
                shutil.copymode(target, at)
            os.replace(at, target)


def write_unique(path: str, bytes: bytearray) -> str:
    """Writes a new file, stem_1.ext when the name is taken."""
    root, ext = os.path.splitext(path)
    candidate = path
    count = 0
    while os.path.lexists(candidate):
        count += 1
        candidate = f"{root}_{count}{ext}"
    write_bytes(candidate, bytes, overwrite=False)
    return candidate


def temp_file() -> Temp:
    """A new empty file, removed when it is no longer used."""
    handle, path = tempfile.mkstemp(prefix="hsy-")
    os.close(handle)
    return Temp(path)


def temp_dir() -> Temp:
    """A new empty folder, removed when it is no longer used."""
    return Temp(tempfile.mkdtemp(prefix="hsy-"))


def stat(path: str, follow: bool = True) -> Stat:
    """The size, the kind, the dates and the permissions of a file."""
    with io_errors(path):
        info = os.stat(path, follow_symlinks=follow)
    found = Kind.File
    if os.path.isdir(path):
        found = Kind.Dir
    if not follow and os.path.islink(path):
        found = Kind.Link
    windows = os.name == "nt"
    return Stat(
        size=info.st_size,
        kind=found,
        modified=info.st_mtime,
        accessed=info.st_atime,
        changed=None if windows else info.st_ctime,
        created=getattr(info, "st_birthtime", None),
        mode=None if windows else info.st_mode & 0o7777,
    )


def set_mode(path: str, mode: int) -> None:
    """Gives a file its permissions."""
    with io_errors(path):
        os.chmod(path, mode)


def link(path: str, to: str) -> None:
    """Makes at path a link to another path."""
    with io_errors(path):
        os.symlink(to, path)


def read_link(path: str) -> str:
    """The path a link leads to."""
    with io_errors(path):
        return os.readlink(path)


def read_text(path: str) -> str:
    """The text a file holds."""
    return decode(read_bytes(path))


def write_text(path: str, text: str) -> None:
    """Writes a whole file."""
    write_bytes(path, bytearray(text.encode()))


def join_within(folder: str, path: str) -> str:
    """Joins a path from outside to a folder, which it may not leave."""
    reason = ""
    if path.startswith(("/", "\\")):
        reason = "an absolute path"
    elif re.match("[A-Za-z]:", path):
        reason = "a path on a drive"
    elif "\0" in path:
        reason = "a NUL byte"
    kept: list[str] = []
    for part in re.split(r"[/\\]", path):
        if reason or part in ("", "."):
            continue
        if part == "..":
            if kept:
                kept.pop()
            else:
                reason = "`..` above the folder"
        elif part.strip(". ") == "":
            reason = "a name of dots and spaces"
        else:
            kept.append(part)
    if reason:
        reason += ": it would not stay within the folder"
        raise IoError(path=path, reason=reason)
    return os.path.join(folder, *kept)


def sanitize_name(
    text: str, fallback: str = "file", ascii: bool = False
) -> str:
    """A text from outside as a plain file name, never a path."""
    bad = "[\\x00-\\x1f\\x7f-\\x9f/\\\\:<>\"|?*\u061c\u200e\u200f"
    bad += "\u202a-\u202e\u2066-\u2069]"
    name = re.sub(bad, "_", text)
    if ascii:
        name = re.sub("[^\\x00-\\x7f]", "_", name)
    name = name.rstrip(". ")
    name = re.sub("^[. -]+", lambda found: "_" * len(found[0]), name)
    if not name:
        return fallback
    device = r"(CON|PRN|AUX|NUL|(COM|LPT)[0-9¹²³]|CONIN\$|CONOUT\$)"
    if re.fullmatch(device, name.split(".")[0].rstrip(" "), re.IGNORECASE):
        name = "_" + name
    if len(name.encode()) > 255:
        start, dot, end = name.rpartition(".")
        if not start or len(end.encode()) > 32:
            start, dot, end = name, "", ""
        room = 255 - len((dot + end).encode())
        start = start.encode()[:room].decode(errors="ignore")
        name = start + dot + end
    return name


def load(path: str, kind: Any) -> Any:
    """What a file holds, read by its extension."""
    text = read_text(path)
    try:
        if extension(path, "json"):
            return parse(text, kind)
        if extension(path, "csv"):
            return read_as(text, kind)
        if extension(path, "toml"):
            return parse_toml(text, kind)
        if extension(path, "yaml") or extension(path, "yml"):
            return parse_yaml(text, kind)
    except (JsonError, CsvError, TomlError, YamlError) as e:
        where = f"line {e.line}: " if e.line else ""
        raise IoError(path=path, reason=where + e.reason) from None
    reason = "the name says no format: `.json`, `.csv`, `.toml` or `.yaml`"
    raise IoError(path=path, reason=reason)


def save(path: str, value: Any) -> None:
    """Writes a value to a file, by its extension."""
    if extension(path, "json"):
        text = to_text(value, indent=2) + "\n"
    elif extension(path, "csv"):
        text = write_as(value)
    elif extension(path, "toml"):
        text = toml_text(value)
    elif extension(path, "yaml") or extension(path, "yml"):
        text = yaml_text(value)
    else:
        reason = "the name says no format: `.json`, `.csv`, `.toml` or `.yaml`"
        raise IoError(path=path, reason=reason)
    write_bytes(path, bytearray(text.encode()))
