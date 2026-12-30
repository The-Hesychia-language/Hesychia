"""JSON, and the dataclasses read from it and written to it."""

import json
import types
import typing
from dataclasses import MISSING, dataclass, fields, is_dataclass
from enum import Enum
from typing import Any, TextIO

from std.helpers import kebab_case
from std.io_tools import read_all


@dataclass
class JsonError(Exception):
    """A text that is not JSON, or does not fit the type asked for."""

    line: int
    column: int
    reason: str

    def __str__(self) -> str:
        return repr(self)


class Misfit(Exception):
    """A value of the wrong kind: where, then why."""

    def __init__(self, where: str, reason: str) -> None:
        super().__init__(where + ": " + reason if where else reason)
        self.where = where
        self.reason = reason


def refuse_constant(name: str) -> None:
    """JSON has no NaN nor Infinity."""
    raise ValueError(name)


def from_value(value: Any, kind: Any = Any) -> Any:
    """A JSON value read as a kind: a dataclass, a list of them..."""
    try:
        return fitted(value, kind)
    except Misfit as e:
        where = e.where.removeprefix(".")
        reason = f"{where}: {e.reason}" if where else e.reason
        raise JsonError(line=0, column=0, reason=reason) from None


def fitted(value: Any, kind: Any) -> Any:
    """The value as a kind, or a Misfit that says where it is not."""
    if kind is Any:
        return value
    origin = typing.get_origin(kind)
    args = typing.get_args(kind)
    if origin in (types.UnionType, typing.Union):
        return None if value is None else fitted(value, args[0])
    if origin is list:
        if not isinstance(value, list):
            raise Misfit("", "expected a list")
        return [
            inside(f"[{i}]", each, args[0]) for i, each in enumerate(value)
        ]
    if origin is dict:
        if not isinstance(value, dict):
            raise Misfit("", "expected an object")
        return {
            name: inside(f".{name}", each, args[1])
            for name, each in value.items()
        }
    if isinstance(kind, type) and issubclass(kind, Enum):
        names = {kebab_case(each.name): each for each in kind}
        if not isinstance(value, str) or value not in names:
            listed = ", ".join(f'"{name}"' for name in names)
            raise Misfit("", f"expected one of {listed}")
        return names[value]
    if is_dataclass(kind):
        return built(value, kind)
    return plain(value, kind)


def inside(where: str, value: Any, kind: Any) -> Any:
    """A part of a value, its place in front of what is wrong."""
    try:
        return fitted(value, kind)
    except Misfit as e:
        raise Misfit(where + e.where, e.reason) from None


def plain(value: Any, kind: Any) -> Any:
    """A text, a number or a bool."""
    is_number = isinstance(value, (int, float)) and value is not True
    is_number = is_number and value is not False
    if kind is str and not isinstance(value, str):
        raise Misfit("", "expected a text")
    if kind is bool and not isinstance(value, bool):
        raise Misfit("", "expected true or false")
    if kind in (int, float) and not is_number:
        raise Misfit("", "expected a number")
    if kind is float:
        return float(value)
    if kind is int:
        if value != int(value):
            raise Misfit("", "expected a whole number")
        return int(value)
    return value


def built(value: Any, kind: Any) -> Any:
    """A dataclass from an object, each field from its name."""
    if not isinstance(value, dict):
        raise Misfit("", "expected an object")
    hints = typing.get_type_hints(kind)
    given = {}
    for f in fields(kind):
        key = f.name.removesuffix("_")
        if f.name in value or key in value:
            held = value.get(f.name, value.get(key))
            given[f.name] = inside(f".{key}", held, hints[f.name])
        elif type(None) in typing.get_args(hints[f.name]):
            if f.default is MISSING:
                given[f.name] = None
        elif f.default is MISSING and f.default_factory is MISSING:
            raise Misfit(f".{key}", "missing")
    return kind(**given)


def whole(digits: str) -> int | float:
    """A whole number, the nearest float past 64 bits."""
    value = int(digits)
    return value if -(1 << 63) <= value < 1 << 64 else float(digits)


def decimal(digits: str) -> float:
    """A float, refused past what one holds."""
    value = float(digits)
    if value - value != 0:
        raise ValueError(digits)
    return value


def parse(text: str, kind: Any = Any) -> Any:
    """Reads JSON as plain values, or as a kind."""
    try:
        value = json.loads(
            text,
            parse_int=whole,
            parse_float=decimal,
            parse_constant=refuse_constant,
        )
    except json.JSONDecodeError as e:
        reason = e.msg[:1].lower() + e.msg[1:]
        raise JsonError(line=e.lineno, column=e.colno, reason=reason) from None
    except ValueError:
        raise JsonError(line=1, column=1, reason="not a number") from None
    return from_value(value, kind)


def load(f: TextIO, kind: Any = Any) -> Any:
    """Reads the JSON of a file."""
    return parse(read_all(f), kind)


def to_value(x: Any, finite: bool = True) -> Any:
    """Dataclasses and enums as the plain values JSON has, which knows no
    infinity.
    """
    if isinstance(x, float) and x - x != 0:
        return None if finite else x
    if isinstance(x, Enum):
        return kebab_case(x.name)
    if is_dataclass(x):
        return {
            f.name.removesuffix("_"): to_value(getattr(x, f.name), finite)
            for f in fields(x)
        }
    if isinstance(x, dict):
        return {name: to_value(each, finite) for name, each in x.items()}
    if isinstance(x, (list, tuple, bytearray)):
        return [to_value(each, finite) for each in x]
    return x


def to_text(value: Any, indent: int = 0) -> str:
    """A value as JSON: on one line, or indented."""
    return json.dumps(
        to_value(value),
        ensure_ascii=False,
        indent=indent or None,
        separators=(",", ": ") if indent else (",", ":"),
    )


def dump(value: Any, to: TextIO | None = None, indent: int = 0) -> None:
    """Writes a value as JSON."""
    print(to_text(value, indent), file=to)
