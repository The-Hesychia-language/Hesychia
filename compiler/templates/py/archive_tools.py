"""Files and folders kept in one file, and bytes made smaller."""

import builtins
import calendar
import gzip
import io
import os
import re
import stat
import tarfile
import time
import zipfile
import zlib
from dataclasses import dataclass

from std.fs_tools import Kind, join_within, read_bytes, write_bytes
from std.io_tools import IoError, io_errors

LIMIT = 1073741824


@dataclass
class ArchiveError(Exception):
    """An archive that cannot be read or made."""

    path: str
    reason: str

    def __str__(self) -> str:
        return repr(self)


@dataclass
class Entry:
    """What an archive holds: a file, a folder, or a link."""

    path: str
    kind: Kind
    size: int
    modified: float
    target: str


@dataclass
class Item:
    """An entry, its permissions, and its bytes."""

    entry: Entry
    mode: int
    data: bytes


def compress(data: bytearray) -> bytearray:
    """The bytes made smaller, in the gzip format."""
    return bytearray(gzip.compress(data, mtime=0))


def decompress(data: bytearray, limit: int = LIMIT) -> bytearray:
    """The bytes that were compressed, by gzip or zlib."""
    return inflated(data, limit, "")


def inflated(data: bytearray, limit: int, path: str) -> bytearray:
    """The same, for the archive at a path."""
    out = bytearray()
    left = bytes(data)
    while True:
        reader = zlib.decompressobj(47)
        try:
            out += reader.decompress(left, limit + 1 - len(out))
        except zlib.error:
            reason = "this is not compressed data, or it is damaged"
            raise ArchiveError(path=path, reason=reason) from None
        if len(out) > limit:
            reason = f"it holds more than the limit of {limit} bytes"
            raise ArchiveError(path, f"{reason}: `limit=` raises it")
        if not reader.eof:
            raise ArchiveError(path=path, reason="the compressed data is cut")
        left = reader.unused_data
        if not left.startswith(b"\x1f\x8b"):
            return out


def format_of(path: str) -> str:
    """The format the name of an archive says."""
    for end, name in (
        (".tar.gz", "tar.gz"), (".tgz", "tar.gz"),
        (".tar", "tar"), (".zip", "zip"),
    ):
        if path.lower().endswith(end):
            return name
    reason = "the name of an archive ends with"
    reason += " `.tar`, `.tar.gz`, `.tgz` or `.zip`"
    raise ArchiveError(path=path, reason=reason)


def items_of(path: str, limit: int) -> builtins.list[Item]:
    """Everything an archive holds, in its order."""
    shape = format_of(path)
    data = read_bytes(path)
    if shape == "tar.gz":
        data = inflated(data, limit, path)
    try:
        if shape == "zip":
            with zipfile.ZipFile(io.BytesIO(data)) as held:
                return zip_items(held, limit)
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:") as held:
            return tar_items(held)
    except (tarfile.TarError, zipfile.BadZipFile, EOFError, zlib.error):
        reason = "this archive is cut or damaged"
        raise ArchiveError(path=path, reason=reason) from None


def tar_items(held: tarfile.TarFile) -> builtins.list[Item]:
    """The entries of a tar."""
    out = []
    for each in held:
        name = each.name.rstrip("/")
        kind = Kind.File
        if each.isdir():
            kind = Kind.Dir
        elif each.issym():
            kind = Kind.Link
        elif not each.isfile() and not each.islnk():
            reason = "it is neither a file, a folder nor a link"
            raise ArchiveError(path=name, reason=reason)
        read = held.extractfile(each) if kind == Kind.File else None
        data = read.read() if read else b""
        target = each.linkname if kind == Kind.Link else ""
        entry = Entry(name, kind, len(data), float(each.mtime), target)
        out.append(Item(entry, each.mode, data))
    return out


def zip_items(held: zipfile.ZipFile, limit: int) -> builtins.list[Item]:
    """The entries of a zip."""
    if sum(each.file_size for each in held.infolist()) > limit:
        first = held.infolist()[0].filename
        raise ArchiveError(path=first, reason=over(limit))
    out = []
    for each in held.infolist():
        mode = each.external_attr >> 16
        kind = Kind.Link if stat.S_ISLNK(mode) else Kind.File
        if each.is_dir():
            kind = Kind.Dir
        data = b"" if kind == Kind.Dir else held.read(each)
        modified = float(calendar.timegm((*each.date_time, 0, 0, 0)))
        target = data.decode() if kind == Kind.Link else ""
        size = len(data) if kind == Kind.File else 0
        name = each.filename.rstrip("/")
        entry = Entry(name, kind, size, modified, target)
        out.append(Item(entry, stat.S_IMODE(mode) or 0o644, data))
    return out


def over(limit: int) -> str:
    """Why an archive too large is refused."""
    reason = f"the archive holds more than the limit of {limit} bytes"
    return f"{reason}: `limit=` raises it"


def list(path: str, limit: int = LIMIT) -> builtins.list[Entry]:
    """What an archive holds, without writing anything."""
    return [each.entry for each in items_of(path, limit)]


def stays(entry: Entry) -> bool:
    """Whether a link leads inside the folder, whatever is in it."""
    target = entry.target
    if target == "" or target.startswith("/") or re.search(r"[\\\0]", target):
        return False
    names = [each for each in target.split("/") if each not in ("", ".")]
    ups = 0
    while ups < len(names) and names[ups] == "..":
        ups += 1
    depth = len([p for p in entry.path.split("/") if p not in ("", ".")])
    return ".." not in names[ups:] and ups < depth


def planned(
    items: builtins.list[Item], into: str, overwrite: bool, limit: int
) -> builtins.list[str]:
    """Where each entry goes, once all are found to be sound."""
    places = []
    total = 0
    for item in items:
        entry = item.entry
        try:
            place = join_within(into, entry.path)
        except IoError as e:
            raise ArchiveError(entry.path, e.reason) from None
        total += entry.size
        if total > limit:
            raise ArchiveError(path=entry.path, reason=over(limit))
        if entry.kind != Kind.Dir and place == into:
            raise ArchiveError(entry.path, "an entry without a name")
        if entry.kind == Kind.Link and not stays(entry):
            reason = f"a link to `{entry.target}`"
            reason += ", which may lead out of the folder"
            raise ArchiveError(path=entry.path, reason=reason)
        taken = entry.kind != Kind.Dir and os.path.lexists(place)
        if taken and not overwrite:
            reason = f"`{place}` is already there"
            reason += ": `overwrite=True` replaces it"
            raise ArchiveError(path=entry.path, reason=reason)
        places.append(place)
    links = {
        place for place, item in zip(places, items)
        if item.entry.kind == Kind.Link
    }
    for place, item in zip(places, items):
        if item.entry.kind != Kind.Link and place in links:
            reason = "an entry of the name of a link"
            raise ArchiveError(path=item.entry.path, reason=reason)
        above = os.path.dirname(place)
        while len(above) > len(into):
            if above in links:
                raise ArchiveError(item.entry.path, "an entry behind a link")
            above = os.path.dirname(above)
    return places


def extract(
    path: str, into: str, overwrite: bool = False, limit: int = LIMIT
) -> int:
    """Writes what an archive holds in a folder, all or nothing."""
    items = items_of(path, limit)
    places = planned(items, into, overwrite, limit)
    files = 0
    with io_errors(into):
        os.makedirs(into, exist_ok=True)
        for place, item in zip(places, items):
            if item.entry.kind == Kind.Dir:
                os.makedirs(place, exist_ok=True)
                continue
            os.makedirs(os.path.dirname(place), exist_ok=True)
            if item.entry.kind == Kind.Link:
                continue
            if os.path.islink(place):
                os.remove(place)
            with open(place, "wb") as f:
                f.write(item.data)
            os.chmod(place, (item.mode & 0o755) | 0o600)
            os.utime(place, (item.entry.modified, item.entry.modified))
            files += 1
        # The links last, so that no file is written through one.
        for place, item in zip(places, items):
            if item.entry.kind == Kind.Link:
                if os.path.lexists(place):
                    os.remove(place)
                os.symlink(item.entry.target, place)
        for place, item in reversed([*zip(places, items)]):
            if item.entry.kind == Kind.Dir:
                os.chmod(place, (item.mode & 0o755) | 0o700)
                os.utime(place, (item.entry.modified, item.entry.modified))
    return files


def create(path: str, source: str) -> int:
    """Writes the archive of a file or a folder; how many files."""
    return pack(path, source, path)


def gathered(
    path: str, name: str, without: str
) -> builtins.list[tuple[str, str]]:
    """A path and all it holds, by name, with the name of each."""
    if os.path.lexists(without) and os.path.lexists(path):
        if os.path.samestat(os.lstat(path), os.lstat(without)):
            return []
    out = [(path, name)] if name else []
    if os.path.isdir(path) and not os.path.islink(path):
        for each in sorted(os.listdir(path)):
            inside = f"{name}/{each}" if name else each
            out += gathered(os.path.join(path, each), inside, without)
    return out


def pack(path: str, source: str, without: str) -> int:
    """The same as create, one path being left out."""
    shape = format_of(path)
    top = source.rstrip("/") or "/"
    name = os.path.basename(top)
    out = io.BytesIO()
    files = 0
    with io_errors(source):
        os.lstat(top)
        found = gathered(top, "" if name in (".", "..") else name, without)
        if shape == "zip":
            with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as held:
                for each, inside in found:
                    files += zip_added(held, each, inside)
        else:
            with tarfile.open(fileobj=out, mode="w:") as held:
                for each, inside in found:
                    info = held.gettarinfo(each, inside)
                    info.uid = info.gid = 0
                    info.uname = info.gname = ""
                    if info.isreg() or info.islnk():
                        info.type = tarfile.REGTYPE
                        info.size = os.path.getsize(each)
                        files += 1
                        with open(each, "rb") as f:
                            held.addfile(info, f)
                    else:
                        held.addfile(info)
    data = bytearray(out.getvalue())
    write_bytes(path, compress(data) if shape == "tar.gz" else data)
    return files


def zip_added(held: zipfile.ZipFile, path: str, name: str) -> int:
    """Adds a file, a folder or a link to a zip; 1 for a file."""
    known = os.lstat(path)
    date = time.gmtime(max(known.st_mtime, 315532800))[:6]
    info = zipfile.ZipInfo(name, date)
    info.external_attr = known.st_mode << 16
    info.compress_type = zipfile.ZIP_DEFLATED
    if stat.S_ISLNK(known.st_mode):
        held.writestr(info, os.readlink(path))
    elif stat.S_ISDIR(known.st_mode):
        info.filename += "/"
        info.external_attr |= 0x10
        held.writestr(info, b"")
    else:
        held.writestr(info, read_bytes(path))
        return 1
    return 0


def backup(source: str, into: str, keep: int = 0) -> str:
    """Packs a folder under its name and the date, in UTC."""
    top = source.rstrip("/") or "/"
    name = os.path.basename(top)
    if name in (".", ".."):
        reason = "name the folder itself: a backup is called by its name"
        raise ArchiveError(path=source, reason=reason)
    name = name or "root"
    with io_errors(into):
        os.makedirs(into, exist_ok=True)
    while True:
        stamp = time.strftime("%Y-%m-%d-%H%M%S", time.gmtime())
        path = os.path.join(into, f"{name}-{stamp}.tar.gz")
        if not os.path.exists(path):
            break
        time.sleep(0.1)
    pack(path, top, into)
    shape = re.escape(name) + r"-\d{4}-\d\d-\d\d-\d{6}\.tar\.gz"
    if keep > 0:
        mine = [p for p in os.listdir(into) if re.fullmatch(shape, p)]
        for oldest in sorted(mine)[:-keep]:
            if oldest != os.path.basename(path):
                with io_errors(into):
                    os.remove(os.path.join(into, oldest))
    return path
