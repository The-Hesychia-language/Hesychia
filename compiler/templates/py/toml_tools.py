"""TOML, and the dataclasses read from it and written to it."""

import datetime
import json
import re
import tomllib
from dataclasses import dataclass
from typing import Any, TextIO

from std.io_tools import read_all
from std.json_tools import Misfit, fitted, to_value


@dataclass
class TomlError(Exception):
    """A text that is not TOML, or does not fit the type asked for."""

    line: int
    column: int
    reason: str

    def __str__(self) -> str:
        return repr(self)


def undated(value: Any) -> Any:
    """The same value, its dates and times as texts."""
    if isinstance(value, (datetime.date, datetime.time)):
        return value.isoformat().replace("+00:00", "Z")
    if isinstance(value, dict):
        return {name: undated(each) for name, each in value.items()}
    if isinstance(value, list):
        return [undated(each) for each in value]
    return value


def parse(text: str, kind: Any = Any) -> Any:
    """Reads TOML as plain values, or as a kind."""
    try:
        return fitted(undated(tomllib.loads(text)), kind)
    except tomllib.TOMLDecodeError as e:
        found = re.fullmatch(r"(.*) \(at line (\d+), column (\d+)\)", str(e))
        reason, line, column = found.groups() if found else (str(e), 0, 0)
        reason = reason[:1].lower() + reason[1:]
        raise TomlError(int(line), int(column), reason) from None
    except Misfit as e:
        where = e.where.removeprefix(".")
        reason = f"{where}: {e.reason}" if where else e.reason
        raise TomlError(line=0, column=0, reason=reason) from None


def load(f: TextIO, kind: Any = Any) -> Any:
    """Reads the TOML of a file."""
    return parse(read_all(f), kind)


def key_text(key: str) -> str:
    """A key, in quotes when it needs them."""
    bare = re.fullmatch(r"[A-Za-z0-9_-]+", key)
    return key if bare else json.dumps(key, ensure_ascii=False)


def inline(value: Any) -> str:
    """A value written after its key."""
    if isinstance(value, dict):
        held = present(value).items()
        parts = [f"{key_text(name)} = {inline(each)}" for name, each in held]
        return "{ " + ", ".join(parts) + " }" if parts else "{}"
    if isinstance(value, list):
        return "[" + ", ".join(inline(each) for each in value) + "]"
    if value is None:
        raise TomlError(line=0, column=0, reason="TOML has no empty value")
    return json.dumps(value, ensure_ascii=False).replace("\x7f", "\\u007f")


def present(table: dict[str, Any]) -> dict[str, Any]:
    """The keys of a table that hold something."""
    return {name: each for name, each in table.items() if each is not None}


def is_tables(value: Any) -> bool:
    """Whether a value is a list of tables, written under `[[name]]`."""
    if not isinstance(value, list) or not value:
        return False
    return all(isinstance(each, dict) for each in value)


def written(table: dict[str, Any], path: str) -> list[str]:
    """A table as blocks of lines: its own keys, then the tables inside."""
    own = []
    blocks = []
    for name, value in present(table).items():
        inside = f"{path}.{key_text(name)}" if path else key_text(name)
        if isinstance(value, dict):
            under = written(value, inside)
            blocks += [f"[{inside}]\n{under[0]}", *under[1:]]
        elif is_tables(value):
            for each in value:
                under = written(each, inside)
                blocks += [f"[[{inside}]]\n{under[0]}", *under[1:]]
        else:
            own.append(f"{key_text(name)} = {inline(value)}\n")
    return ["".join(own), *blocks]


def to_text(value: Any) -> str:
    """A dataclass or a dict as TOML."""
    table = to_value(value)
    if not isinstance(table, dict):
        raise TomlError(line=0, column=0, reason="TOML is written of a table")
    return "\n".join(block for block in written(table, "") if block)


def dump(value: Any, to: TextIO | None = None) -> None:
    """Writes a value as TOML."""
    print(to_text(value), end="", file=to)
