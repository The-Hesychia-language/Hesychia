"""Tables of text, and the dataclasses read from their rows."""

import csv
import dataclasses
import io
import re
import types
import typing
from dataclasses import MISSING, dataclass, is_dataclass
from enum import Enum
from typing import Any, TextIO

from std.helpers import ParseError, kebab_case, key_of, parse_float, parse_int
from std.io_tools import read_all


@dataclass
class CsvError(Exception):
    """A text that is not a table, or a row that does not fit."""

    line: int
    column: str
    reason: str

    def __str__(self) -> str:
        return repr(self)


def fields_of(text: str, sep: str) -> list[list[str]]:
    """The cells of each line that is not empty."""
    if len(sep.encode()) != 1 or sep in '"\r\n':
        reason = "the separator is one character, not a quote or a line break"
        raise CsvError(line=0, column="", reason=reason)
    plain = f"[^{re.escape(sep)}\"\r\n]*+"
    quoted = f'"((?:[^"]|"")*+)("?)({plain})'
    rows = []
    at = 0
    while at < len(text):
        if text[at] in "\r\n":
            at += 1
            continue
        row = []
        while True:
            found = re.compile(f"{quoted}|({plain})").match(text, at)
            if found is None or found[2] == "":
                line = text.count("\n") + 1
                raise CsvError(line, "", "a quoted field is not closed")
            cell = found[4]
            if cell is None:
                cell = found[1].replace('""', '"') + found[3]
            row.append(cell)
            at = found.end()
            if text[at:at + 1] == '"':
                line = text.count("\n", 0, at) + 1
                reason = "a quote inside a field that is not quoted"
                raise CsvError(line, "", reason)
            if text[at:at + 1] != sep:
                break
            at += 1
        rows.append(row)
    return rows


def check_width(rows: list[list[str]]) -> None:
    """Every row is as long as the first."""
    for r, row in enumerate(rows):
        if len(row) != len(rows[0]):
            reason = f"{len(row)} fields where the header has {len(rows[0])}"
            raise CsvError(line=r + 1, column="", reason=reason)


def cell_value(cell: str, kind: Any) -> Any:
    """The text of a cell read as the type of a field."""
    if typing.get_origin(kind) in (types.UnionType, typing.Union):
        if cell == "":
            return None
        return cell_value(cell, typing.get_args(kind)[0])
    if kind is bool:
        if cell not in ("true", "false"):
            raise ValueError(f"`{cell}`: expected true or false")
        return cell == "true"
    try:
        if kind is int:
            return parse_int(cell)
        if kind is float:
            return parse_float(cell)
    except ParseError as e:
        raise ValueError(f"`{cell}`: {e.reason}") from None
    if isinstance(kind, type) and issubclass(kind, Enum):
        names = {kebab_case(each.name): each for each in kind}
        if cell not in names:
            raise ValueError(f"`{cell}` is not one of {', '.join(names)}")
        return names[cell]
    return cell


def structs(rows: list[list[str]], kind: Any) -> list[Any]:
    """Each row after the first as a dataclass."""
    if not rows:
        return []
    check_width(rows)
    hints = typing.get_type_hints(kind)
    out = []
    for r, row in enumerate(rows[1:]):
        given = {}
        for f in dataclasses.fields(kind):
            key = key_of(f)
            if key in rows[0]:
                cell = row[rows[0].index(key)]
                try:
                    given[f.name] = cell_value(cell, hints[f.name])
                except ValueError as e:
                    raise CsvError(r + 2, key, str(e)) from None
            elif f.default is MISSING and f.default_factory is MISSING:
                if type(None) not in typing.get_args(hints[f.name]):
                    raise CsvError(1, key, "no column of this name")
                given[f.name] = None
        out.append(kind(**given))
    return out


def parse(text: str, sep: str = ",", kind: Any = list) -> Any:
    """The rows of a text, as lists, as dicts or as dataclasses."""
    rows = fields_of(text, sep)
    if is_dataclass(kind):
        return structs(rows, kind)
    if kind is not dict and typing.get_origin(kind) is not dict:
        return rows
    check_width(rows)
    return [dict(zip(rows[0], row)) for row in rows[1:]]


def load(f: TextIO, sep: str = ",", kind: Any = list) -> Any:
    """The rows of a file."""
    return parse(read_all(f), sep, kind)


def cell_text(value: Any) -> str:
    """A value as the text of a cell."""
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, Enum):
        return kebab_case(value.name)
    return str(value)


def to_text(rows: Any, sep: str = ",") -> str:
    """Rows as CSV, with a header for dicts and dataclasses."""
    lines = []
    if rows and isinstance(rows[0], dict):
        names = list(rows[0])
        lines.append(names)
        for r, row in enumerate(rows):
            for name in names:
                if name not in row:
                    raise CsvError(r + 2, "", f"no `{name}` in this row")
            lines.append([row[name] for name in names])
    elif rows and is_dataclass(rows[0]):
        names = [f.name for f in dataclasses.fields(rows[0])]
        lines.append([key_of(f) for f in dataclasses.fields(rows[0])])
        for row in rows:
            lines.append([cell_text(getattr(row, name)) for name in names])
    else:
        lines = rows
    out = io.StringIO(newline="")
    csv.writer(out, delimiter=sep, lineterminator="\n").writerows(lines)
    return out.getvalue()


def dump(rows: Any, to: TextIO | None = None, sep: str = ",") -> None:
    """Writes rows as CSV."""
    print(to_text(rows, sep), end="", file=to)


def guess_sep(text: str) -> str:
    """The separator the first line holds the most of."""
    bare = re.sub('"[^"]*("|$)', '"', text).strip("\r\n")
    line = re.split("[\r\n]", bare)[0]
    return max(",;\t|", key=line.count)


def decode(bytes: bytearray) -> str:
    """The text of a file in UTF-8, UTF-16 or Windows-1252."""
    if bytes[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return bytes.decode("utf-16", errors="replace")
    try:
        return bytes.decode("utf-8-sig")
    except UnicodeDecodeError:
        return bytes.decode("cp1252", errors="replace")


def tidy(bytes: bytearray) -> list[list[str]]:
    """The table in a file, whatever wrote it, with named columns."""
    text = decode(bytes)
    if re.match("sep=[^\x80-\uffff][\r\n]", text, re.IGNORECASE):
        sep = text[4]
        text = text[5:]
    else:
        sep = guess_sep(text)
    rows = [[cell.strip() for cell in row] for row in fields_of(text, sep)]
    check_width(rows)
    if sep != ",":
        for row in rows[1:]:
            for i, cell in enumerate(row):
                if re.fullmatch(r"[+-]?\d+,\d+", cell):
                    row[i] = cell.replace(",", ".")
    if rows:
        rows[0] = column_names(rows[0])
    return rows


def column_names(header: list[str]) -> list[str]:
    """A name for each column, that no other has."""
    names: list[str] = []
    for i, cell in enumerate(header):
        base = cell or f"column {i + 1}"
        name = base
        n = 2
        while name in names or (n > 2 and name in header):
            name = f"{base} ({n})"
            n += 1
        names.append(name)
    return names


def read_as(text: str, kind: Any) -> Any:
    """A text read as a list of rows of a kind."""
    return parse(text, guess_sep(text), typing.get_args(kind)[0])


def write_as(rows: Any) -> str:
    """A list of rows as CSV."""
    return to_text(rows)
