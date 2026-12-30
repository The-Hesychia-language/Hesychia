"""The command line, read into a dataclass that describes it."""

import inspect
import os
import re
import sys
import types
import typing
from dataclasses import MISSING, dataclass, fields, is_dataclass
from enum import Enum
from typing import Any

from std.helpers import ParseError, kebab_case, key_of, parse_float, parse_int


@dataclass
class ArgsError(Exception):
    """A command line that does not fit, and why."""

    reason: str

    def __str__(self) -> str:
        return repr(self)


def has_default(f: Any) -> bool:
    """Whether a field may be left out for its default."""
    return f.default is not MISSING or f.default_factory is not MISSING


def optional(kind: Any) -> bool:
    """Whether a type takes None."""
    return typing.get_origin(kind) in (types.UnionType, typing.Union)


def converted(text: str, kind: Any, shown: str) -> Any:
    """A word read as the type of a field."""
    if optional(kind):
        kind = typing.get_args(kind)[0]
    try:
        if kind is int:
            return parse_int(text)
        if kind is float:
            return parse_float(text)
    except ParseError as e:
        reason = f"{shown}: `{text}`: {e.reason}"
        raise ArgsError(reason=reason) from None
    if isinstance(kind, type) and issubclass(kind, Enum):
        names = {kebab_case(each.name): each for each in kind}
        if text not in names:
            listed = ", ".join(names)
            reason = f"{shown}: `{text}` is not one of {listed}"
            raise ArgsError(reason=reason)
        return names[text]
    return text


def sort_out(
    words: list[str], options: dict[str, Any], shorts: dict[str, str]
) -> tuple[dict[str, str], list[str]]:
    """What each option was given, and the other words."""
    given: dict[str, str] = {}
    others = []
    left = list(words)
    while left:
        word = left.pop(0)
        if word == "--":
            others.extend(left)
            break
        if word == "-" or re.match("[^-]|-[0-9]|$", word):
            others.append(word)
            continue
        name, equal, value = word.partition("=")
        name = shorts.get(name, name)
        if name not in options or (equal and not word.startswith("--")):
            raise ArgsError(reason=f"unknown option `{word}`")
        if options[name] is bool:
            if equal:
                raise ArgsError(reason=f"`{name}` takes no value")
            value = "true"
        elif not equal:
            if not left:
                raise ArgsError(reason=f"`{word}` needs a value")
            value = left.pop(0)
        given[name] = value
    return given, others


def option_of(f: Any) -> str:
    """The option of a field: --dry-run for dry_run."""
    return "--" + key_of(f).replace("_", "-")


def commands_of(kind: Any) -> dict[str, Any]:
    """The commands of a program: one class for each."""
    if is_dataclass(kind):
        return {}
    start = kind.__name__
    return {
        kebab_case(each.__name__.removeprefix(start)): each
        for each in kind.__subclasses__()
    }


def is_list(kind: Any) -> bool:
    """Whether a field takes every word left."""
    return typing.get_origin(kind) is list


def parse(words: list[str], kind: Any) -> Any:
    """Words read as a dataclass, or as the one a command names."""
    commands = commands_of(kind)
    if commands:
        if not words:
            raise ArgsError(reason="a command is missing")
        if words[0] not in commands:
            raise ArgsError(reason=f"unknown command `{words[0]}`")
        kind = commands[words[0]]
        words = words[1:]
    hints = typing.get_type_hints(kind)
    options = {}
    shorts = {}
    for f in fields(kind):
        hint = hints[f.name]
        if is_list(hint):
            continue
        if hint is bool or has_default(f) or optional(hint):
            options[option_of(f)] = hint
        if "short" in f.metadata:
            shorts["-" + f.metadata["short"]] = option_of(f)
    given, others = sort_out(words, options, shorts)
    made: dict[str, Any] = {}
    for f in fields(kind):
        option = option_of(f)
        hint = hints[f.name]
        if hint is bool:
            made[f.name] = option in given or f.default is True
        elif option in given:
            made[f.name] = converted(given[option], hint, option)
        elif option in options:
            if not has_default(f):
                made[f.name] = None
        elif is_list(hint):
            item = typing.get_args(hint)[0]
            made[f.name] = [
                converted(each, item, f"<{key_of(f)}>") for each in others
            ]
            others = []
        elif others:
            made[f.name] = converted(others.pop(0), hint, f"<{key_of(f)}>")
        else:
            raise ArgsError(reason=f"<{key_of(f)}> is missing")
    if others:
        raise ArgsError(reason=f"unexpected `{others[0]}`")
    return kind(**made)


def value_name(kind: Any) -> str:
    """How the help shows the value of an option."""
    if optional(kind):
        kind = typing.get_args(kind)[0]
    if kind is str:
        return "<text>"
    if isinstance(kind, type) and issubclass(kind, Enum):
        return "<" + "|".join(kebab_case(each.name) for each in kind) + ">"
    return "<n>"


def about(kind: Any) -> str:
    """The docstring written for a class, "" when it has none."""
    text = inspect.cleandoc(kind.__doc__ or "")
    return "" if text.startswith(kind.__name__ + "(") else text


def laid_out(intro: str, usage: str, lines: list[tuple[str, str]]) -> str:
    """A help text, its lines in two columns."""
    out = f"{intro}\n\n" if intro else ""
    out += f"Usage: {usage}\n"
    width = max(len(name) for name, _ in lines)
    for name, text in lines:
        out += "\n" + f"  {name:<{width}}   {text}".rstrip()
    return out


def help(program: str, command: str = "", kind: Any = None) -> str:
    """The text of --help, from the comments of a dataclass."""
    commands = commands_of(kind)
    if command in commands:
        return help(f"{program} {command}", kind=commands[command])
    if commands:
        lines = [
            (name, about(each).replace("\n", " "))
            for name, each in commands.items()
        ]
        text = laid_out(about(kind), f"{program} <command> [options]", lines)
        more = f"`{program} <command> --help` says more about a command."
        return f"{text}\n\n{more}"
    hints = typing.get_type_hints(kind)
    usage = program
    lines = []
    for f in fields(kind):
        hint = hints[f.name]
        text = f.metadata.get("help", "")
        option = option_of(f)
        if "short" in f.metadata:
            option = f"-{f.metadata['short']}, {option}"
        if hint is bool:
            lines.append((option, text))
        elif is_list(hint):
            usage += f" [{key_of(f)}...]"
            lines.append((f"<{key_of(f)}>...", text))
        elif has_default(f) or optional(hint):
            if has_default(f):
                value = f.default
                if isinstance(value, Enum):
                    value = kebab_case(value.name)
                text = f"{text} (default: {value})".strip()
            lines.append((f"{option} {value_name(hint)}", text))
        else:
            usage += f" <{key_of(f)}>"
            lines.append((f"<{key_of(f)}>", text))
    lines.append(("--help", "Show this help"))
    return laid_out(about(kind), f"{usage} [options]", lines)


def from_command_line(kind: Any) -> Any:
    """The words given to the program, read as a dataclass."""
    program = os.path.basename(sys.argv[0])
    if program == "__main__.py":
        program = os.path.basename(os.path.dirname(sys.argv[0]))
    words = sys.argv[1:]
    asked = words[:words.index("--")] if "--" in words else words
    if "--help" in asked or "-h" in asked:
        print(help(program, words[0], kind))
        sys.exit(0)
    try:
        return parse(words, kind)
    except ArgsError as e:
        print(f"error: {e.reason}", file=sys.stderr)
        print(f"Try `{program} --help`.", file=sys.stderr)
        sys.exit(2)
