"""What a program does, told line by line."""

import sys
from datetime import datetime, timezone
from enum import Enum
from typing import Any, TextIO

from std.io_tools import IoError
from std.json_tools import to_text


class Level(Enum):
    """How much a line matters."""

    Debug = 0
    Info = 1
    Warning = 2
    Error = 3


class Form(Enum):
    """Lines for people, or JSON for programs."""

    Text = 1
    Json = 2


CHOSEN: dict[str, Any] = {"level": Level.Info, "form": Form.Text, "to": None}


def setup(
    level: Level = Level.Info,
    form: Form = Form.Text,
    to: TextIO | None = None,
) -> None:
    """Chooses the least level written, the form, and where to."""
    if to is not None and not to.writable():
        reason = "this file cannot be written to"
        raise IoError(path="<log>", reason=reason)
    CHOSEN.update(level=level, form=form, to=to)


def escaped(text: str) -> str:
    """A text on one line, its control characters escaped."""
    out = text.replace("\n", "\\n").replace("\t", "\\t")
    return "".join(
        f"\\x{ord(c):02x}" if c < " " or "\x7f" <= c < "\xa0" else c
        for c in out
    )


def worded(text: str) -> str:
    """A value, in quotes when it holds a space, a quote or =."""
    if text and not any(c in text for c in ' "='):
        return escaped(text)
    out = escaped(text.replace("\\", "\\\\").replace('"', '\\"'))
    return f'"{out}"'


def write(level: Level, message: str, values: dict[str, str] | None) -> None:
    """Writes a line, unless it matters too little."""
    if level.value < CHOSEN["level"].value:
        return
    now = datetime.now(timezone.utc)
    given = values or {}
    if CHOSEN["form"] == Form.Text:
        line = f"{now:%Y-%m-%d %H:%M:%S}Z {level.name.upper()} "
        line += escaped(message)
        for key, value in given.items():
            line += f" {escaped(key)}={worded(value)}"
    else:
        pairs = {
            "time": f"{now:%Y-%m-%dT%H:%M:%S}Z",
            "level": level.name.lower(),
            "message": message,
        }
        for key, value in given.items():
            pairs[key + "_" if key in pairs else key] = value
        parts = [f"{to_text(k)}: {to_text(v)}" for k, v in pairs.items()]
        line = "{" + ", ".join(parts) + "}"
    print(line, file=CHOSEN["to"] or sys.stderr, flush=True)


def debug(message: str, fields: dict[str, str] | None = None) -> None:
    """What helps to find a fault."""
    write(Level.Debug, message, fields)


def info(message: str, fields: dict[str, str] | None = None) -> None:
    """What goes as it should."""
    write(Level.Info, message, fields)


def warning(message: str, fields: dict[str, str] | None = None) -> None:
    """What is not as it should be."""
    write(Level.Warning, message, fields)


def error(message: str, fields: dict[str, str] | None = None) -> None:
    """What could not be done."""
    write(Level.Error, message, fields)
