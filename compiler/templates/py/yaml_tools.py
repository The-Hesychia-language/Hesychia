"""YAML, and the dataclasses read from it and written to it."""

import copy
import json
import re
from dataclasses import dataclass
from typing import Any, TextIO

from std.io_tools import read_all
from std.json_tools import Misfit, fitted, to_value

DEEPEST = 200
MOST_COPIED = 1000000
QUOTED_KEY = r"\"(?:[^\"\\\n]|\\.)*\"|'(?:[^'\n]|'')*'"
PLAIN_KEY = (
    r"(?![\[\]{},#&*!|>'\"%@`]|[-?](?:\s|$))"
    r"(?:[^\s:#]|:(?=\S)|(?<=\S)#|[ \t](?!#))+?"
)
KEY = re.compile(rf"({QUOTED_KEY}|{PLAIN_KEY})[ \t]*:(?=\s|$)")
NUMBER = re.compile(
    r"[-+]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][-+]?[0-9]+)?"
)
ESCAPES = {
    "0": "\0", "a": "\a", "b": "\b", "t": "\t", "n": "\n", "v": "\v",
    "f": "\f", "r": "\r", "e": "\x1b", " ": " ", '"': '"', "/": "/",
    "\\": "\\", "N": "\x85", "_": "\xa0", "L": "\u2028", "P": "\u2029",
}


@dataclass
class YamlError(Exception):
    """A text that is not YAML, or does not fit the type asked for."""

    line: int
    column: int
    reason: str

    def __str__(self) -> str:
        return repr(self)


def scalar(text: str) -> Any:
    """What a text without quotes is: a number, true, nothing..."""
    if text in ("", "~", "null", "Null", "NULL"):
        return None
    if text in ("true", "True", "TRUE", "false", "False", "FALSE"):
        return text.lower() == "true"
    if re.fullmatch(r"[-+]?(0|[1-9][0-9]*)", text):
        return -0.0 if text == "-0" else int(text)
    if re.fullmatch(r"0x[0-9a-fA-F]+|0o[0-7]+", text):
        return int(text, 0)
    if NUMBER.fullmatch(text) and not re.fullmatch("[-+]?[0-9]+", text):
        return float(text)
    if re.fullmatch(r"[-+]?\.(inf|Inf|INF)|\.(nan|NaN|NAN)", text):
        return float(text.replace(".", "").lower())
    return text


def weight(value: Any) -> int:
    """How many values a value holds, itself included."""
    if isinstance(value, list):
        return 1 + sum(weight(each) for each in value)
    if isinstance(value, dict):
        return 1 + sum(1 + weight(each) for each in value.values())
    return 1


class Reader:
    """A YAML text, and the place in it."""

    def __init__(self, text: str) -> None:
        self.text = text.replace("\r\n", "\n").removeprefix("\ufeff")
        self.at = 0
        self.anchors: dict[str, Any] = {}
        self.copied = 0
        self.depth = 0

    def error(self, reason: str, at: int | None = None) -> YamlError:
        """What is wrong, and where."""
        at = self.at if at is None else at
        line = self.text.count("\n", 0, at) + 1
        column = at - self.text.rfind("\n", 0, at)
        return YamlError(line=line, column=column, reason=reason)

    def column(self) -> int:
        return self.at - self.text.rfind("\n", 0, self.at) - 1

    def ahead(self, pattern: str) -> re.Match[str] | None:
        return re.compile(pattern).match(self.text, self.at)

    def skip(self, pattern: str) -> str:
        found = self.ahead(pattern)
        self.at = found.end() if found else self.at
        return found[0] if found else ""

    def line_is_over(self) -> bool:
        """Passes the spaces and the comment that end a line."""
        start = self.at
        spaces = self.skip(r"[ \t]*")
        if self.ahead(r"(?<!\S)#"):
            self.skip(r"[^\n]*")
        if self.at == len(self.text) or self.text[self.at] == "\n":
            return True
        self.at = start + len(spaces)
        return False

    def next_content(self, flow: bool = False) -> bool:
        """Goes to the next thing written; whether there is one."""
        while self.line_is_over():
            if self.at == len(self.text):
                return False
            self.at += 1
        start = self.text.rfind("\n", 0, self.at) + 1
        if not flow and "\t" in self.text[start:self.at]:
            if not self.text[start:self.at].strip():
                reason = "a tab indents this line: YAML takes spaces only"
                raise self.error(reason, start)
        return not (self.column() == 0 and self.ahead(r"(---|\.\.\.)(\s|$)"))

    def documents(self) -> list[Any]:
        """Every document of the text."""
        out = []
        while True:
            self.anchors = {}
            more = self.next_content()
            while self.ahead("%"):
                if not self.ahead("%YAML"):
                    raise self.error("only the directive `%YAML` is read")
                self.skip(r"[^\n]*")
                more = self.next_content()
            if self.column() == 0 and self.skip(r"---(?=\s|$)"):
                more = self.next_content()
            if more:
                out.append(self.value(-1))
                if self.next_content():
                    reason = "expected the end of the document"
                    reason += ": check how this line is indented"
                    raise self.error(reason)
            while self.skip(r"\.\.\.(?=\s|$)"):
                self.next_content()
            if self.at == len(self.text):
                return out

    def value(self, above: int, after: bool = False) -> Any:
        """The value that starts here, set further right than above; after a
        key or a dash when it is on the same line.
        """
        self.depth += 1
        if self.depth > DEEPEST:
            raise self.error(f"more than {DEEPEST} levels")
        start = self.at
        name, is_text = self.marks()
        if (name or is_text) and self.line_is_over():
            after = False
            if not self.next_content() or self.column() <= above:
                self.depth -= 1
                self.keep(name, None)
                return "" if is_text else None
        made = self.unmarked(above, after, is_text, start)
        self.keep(name, made)
        self.depth -= 1
        return made

    def keep(self, name: str, value: Any) -> None:
        if name:
            self.anchors[name] = value

    def marks(self) -> tuple[str, bool]:
        """The anchor of a value, and whether it is said to be a text."""
        name = ""
        is_text = False
        while found := self.ahead(r"[&!][^\s,\[\]{}]*"):
            if found[0].startswith("&"):
                name = found[0][1:]
                if not name:
                    raise self.error("a name is missing after `&`")
            elif found[0] in ("!!str", "!"):
                is_text = True
            else:
                reason = f"the tag `{found[0]}` is not read"
                reason += ": only the program it is made for knows it"
                raise self.error(reason)
            self.at = found.end()
            self.skip(r"[ \t]*")
        return name, is_text

    def unmarked(
        self, above: int, after: bool, is_text: bool, start: int
    ) -> Any:
        """The same, its anchor read."""
        if self.ahead(r"\?(\s|$)"):
            reason = "a key after `? ` is not read"
            raise self.error(f"{reason}: a key is a text, followed by `: `")
        dash = self.ahead(r"-(\s|$)")
        key = KEY.match(self.text, self.at)
        if after and (dash or key):
            what = "a list" if dash else "a mapping"
            reason = f"{what} starts on a line of its own"
            if key and not dash:
                reason += "; quote a text that holds `: `"
            raise self.error(reason)
        if dash:
            return self.block_list(self.column())
        if key:
            return self.block_dict(self.column())
        if found := self.ahead(r"\*([^\s,\[\]{}]+)"):
            self.at = found.end()
            made = self.alias(found[1], start)
        elif self.ahead(r"[\[{]"):
            made = self.flow()
        elif self.ahead("[\"']"):
            made = self.quoted(above)
        elif self.ahead("[|>]"):
            return self.block_text(above)
        else:
            made = self.plain(above, is_text)
        if not self.line_is_over():
            raise self.error("expected the end of the line")
        return made

    def alias(self, name: str, start: int) -> Any:
        """A copy of the value an anchor names."""
        if name not in self.anchors:
            raise self.error(f"no anchor `&{name}` comes before", start)
        self.copied += weight(self.anchors[name])
        if self.copied > MOST_COPIED:
            reason = "the aliases of this text copy too much"
            raise self.error(reason, start)
        return copy.deepcopy(self.anchors[name])

    def block_list(self, column: int) -> list[Any]:
        """Items after dashes, one under the other."""
        out = []
        while True:
            self.at += 1
            if self.line_is_over():
                if self.next_content() and self.column() > column:
                    out.append(self.value(column))
                else:
                    out.append(None)
            else:
                out.append(self.value(column))
            if not self.next_content() or self.column() != column:
                return out
            if not self.ahead(r"-(\s|$)"):
                return out

    def block_dict(self, column: int) -> dict[str, Any]:
        """Keys and their values, one under the other."""
        out: dict[str, Any] = {}
        merged: list[Any] = []
        while key := KEY.match(self.text, self.at):
            start = self.at
            name = self.key_text(key[1])
            self.at = key.end()
            if self.line_is_over():
                made = None
                if self.next_content():
                    low = self.column()
                    dash = self.ahead(r"-(\s|$)")
                    if low > column or (low == column and dash):
                        made = self.value(column - (low == column))
            else:
                self.skip(r"[ \t]*")
                made = self.value(column, after=True)
            if name == "<<":
                merged.append((made, start))
            else:
                self.add(out, name, made, start)
            if not self.next_content() or self.column() != column:
                break
        return self.merge(out, merged)

    def key_text(self, written: str) -> str:
        if written[0] not in "\"'":
            return written
        reader = Reader(written)
        return reader.quoted()

    def add(self, out: dict[str, Any], name: str, v: Any, start: int) -> None:
        if name in out:
            raise self.error(f"the key `{name}` is given twice", start)
        out[name] = v

    def merge(self, out: dict[str, Any], merged: list[Any]) -> dict[str, Any]:
        """Adds what `<<` takes in, where nothing else is said."""
        for made, start in merged:
            for each in made if isinstance(made, list) else [made]:
                if not isinstance(each, dict):
                    reason = "`<<` takes a mapping, or a list of them"
                    raise self.error(reason, start)
                for name, value in each.items():
                    out.setdefault(name, value)
        return out

    def plain(self, above: int, is_text: bool) -> Any:
        """A text without quotes, that may go on under itself."""
        if found := self.ahead(r"[\]},%@`*&!|>]"):
            reason = f"a text that starts with `{found[0]}` needs quotes"
            raise self.error(reason)
        start = self.at
        out = self.plain_line()
        many = False
        while self.skip(r"[ \t]*(?=\n)") or self.ahead("\n"):
            back = self.at
            blank = 0
            while self.ahead(r"\n[ \t]*(?=\n)"):
                self.skip(r"\n[ \t]*")
                blank += 1
            self.skip(r"\n[ \t]*")
            ended = self.at == len(self.text) or self.ahead("#")
            marker = self.column() == 0 and self.ahead(r"(---|\.\.\.)(\s|$)")
            if ended or marker or self.column() <= above:
                self.at = back
                break
            if key := KEY.match(self.text, self.at):
                reason = "a `: ` in a text without quotes"
                reason += ": quote it, or check how this line is indented"
                raise self.error(reason, key.end() - 1)
            out += ("\n" * blank or " ") + self.plain_line()
            many = True
        return out if many or is_text else self.whole(scalar(out), start)

    def plain_line(self) -> str:
        found = self.skip(r"(?:[^\s:#]|:(?=\S)|(?<=\S)#|[ \t]+(?=[^\s#]))+")
        return found.strip(" \t")

    def whole(self, value: Any, start: int) -> Any:
        if type(value) is int and not -(1 << 63) <= value < 1 << 64:
            reason = "a whole number past 64 bits would lose digits"
            raise self.error(f"{reason}: quote it", start)
        return value

    def quoted(self, above: int = -1) -> str:
        """A text between quotes, its lines joined."""
        start = self.at
        mark = self.text[self.at]
        self.at += 1
        out = ""
        while True:
            if self.at >= len(self.text):
                raise self.error("this quote is never closed", start)
            c = self.text[self.at]
            if c == mark == "'" and self.ahead("''"):
                out += "'"
                self.at += 2
            elif c == mark:
                self.at += 1
                return out
            elif c == "\\" and mark == '"':
                out += self.escape()
            elif c == "\n":
                blank = len(self.skip(r"\s+").split("\n")) - 2
                out = out.rstrip(" \t") + ("\n" * blank or " ")
                if self.at < len(self.text) and self.column() <= above:
                    reason = "this line of a quoted text is not indented"
                    raise self.error(f"{reason} enough")
            else:
                out += c
                self.at += 1

    def escape(self) -> str:
        """What a backslash stands for."""
        if self.ahead(r"\\\n"):
            self.skip(r"\\\n\s*")
            return ""
        if found := self.ahead(
            r"\\(?:x([0-9a-fA-F]{2})|u([0-9a-fA-F]{4})|U([0-9a-fA-F]{8}))"
        ):
            self.at = found.end()
            code = int(found[1] or found[2] or found[3], 16)
            if 0xD800 <= code < 0xDC00:
                low = self.skip(r"\\u[dD][c-fC-F][0-9a-fA-F]{2}")
                if low:
                    code = 0x10000 + ((code - 0xD800) << 10)
                    code += int(low[2:], 16) - 0xDC00
            return chr(code)
        c = self.text[self.at + 1:self.at + 2]
        if c not in ESCAPES:
            reason = "no such escape: write `\\\\` for a backslash"
            raise self.error(f"{reason}, or use single quotes", self.at + 1)
        self.at += 2
        return ESCAPES[c]

    def block_text(self, above: int) -> str:
        """A text after `|` or `>`, on the lines below."""
        start = self.at
        head = self.skip(r"[|>][-+1-9]*")
        if not self.line_is_over():
            reason = "a text after `|` or `>` starts on the next line"
            raise self.error(reason, start + 1)
        digits = re.sub("[^1-9]", "", head)
        low = max(above, 0) + int(digits) if digits else None
        lines: list[str] = []
        while self.at < len(self.text):
            line = self.ahead(r"\n([^\n]*)")
            if line is None:
                break
            text = line[1]
            if above < 0 and re.match(r"(---|\.\.\.)(\s|$)", text):
                break
            deep = len(text) - len(text.lstrip(" "))
            if text.strip(" "):
                low = deep if low is None else low
                if deep < low or deep <= above:
                    break
            lines.append("" if low is None else text[low:])
            self.at = line.end()
        ending = "\n"
        if lines and self.at == len(self.text):
            # The text ends here: its last line has no line break of its own.
            if lines[-1].strip(" "):
                ending = ""
            else:
                lines.pop()
        text = "\n".join(lines)
        if head[0] == ">":
            text = folded(lines)
        body = text.rstrip("\n")
        if "-" in head or (not body and "+" not in head):
            return body
        return (text if "+" in head else body) + ending

    def flow(self) -> Any:
        """A list or a mapping between brackets."""
        self.depth += 1
        if self.depth > DEEPEST:
            raise self.error(f"more than {DEEPEST} levels")
        start = self.at
        is_list = self.text[self.at] == "["
        end = "]" if is_list else "}"
        self.at += 1
        items: list[Any] = []
        held: dict[str, Any] = {}
        merged: list[Any] = []
        while True:
            if not self.next_content(flow=True):
                raise self.error("this bracket is never closed", start)
            if self.text[self.at] == end:
                self.at += 1
                self.depth -= 1
                return items if is_list else self.merge(held, merged)
            at = self.at
            made = self.flow_value()
            pair = self.flow_pair()
            if is_list:
                items.append({str(made): pair[0]} if pair else made)
            elif made == "<<":
                merged.append((pair[0] if pair else None, at))
            else:
                name = self.text[at:self.at].split(":")[0].strip()
                if isinstance(made, str):
                    name = made
                self.add(held, name, pair[0] if pair else None, at)
            if not self.next_content(flow=True):
                raise self.error("this bracket is never closed", start)
            if not self.skip(",") and self.text[self.at] != end:
                raise self.error(f"expected `,` or `{end}`")

    def flow_pair(self) -> list[Any]:
        """The value after a `:` between brackets, if there is one."""
        self.next_content(flow=True)
        if not self.skip(r":(?=[\s,\[\]{}\"']|$)"):
            return []
        self.next_content(flow=True)
        return [None if self.ahead(r"[,\]}]") else self.flow_value()]

    def flow_value(self) -> Any:
        """One value between brackets."""
        start = self.at
        name, is_text = self.marks()
        if (name or is_text) and self.ahead(r"[,\]}]"):
            made = "" if is_text else None
        elif found := self.ahead(r"\*([^\s,\[\]{}]+)"):
            self.at = found.end()
            made = self.alias(found[1], start)
        elif self.ahead(r"[\[{]"):
            made = self.flow()
        elif self.ahead("[\"']"):
            made = self.quoted()
        elif found := self.ahead(r"[&*!|>%@`#]|[-?](?=[\s,\[\]{}])"):
            reason = f"a text that starts with `{found[0]}` needs quotes"
            raise self.error(reason)
        else:
            made = self.skip(
                r"(?:[^\s:#,\[\]{}]|:(?=[^\s,\[\]{}])|(?<=\S)#"
                r"|\s+(?=[^\s#,\[\]{}:]))+"
            )
            if not made:
                raise self.error("expected a value")
            made = re.sub(r"\s*\n\s*", " ", made)
            made = made if is_text else self.whole(scalar(made), start)
        self.keep(name, made)
        return made


def folded(lines: list[str]) -> str:
    """Lines joined by spaces, but where they are set apart."""
    out = ""
    breaks = 0
    last = ""
    for line in lines:
        if line == "":
            breaks += 1
            continue
        if last and " " != last[0] != "\t" and " " != line[0] != "\t":
            out += "\n" * breaks or " "
        else:
            out += "\n" * (breaks + bool(last))
        out += line
        last = line
        breaks = 0
    return out + "\n" * breaks


def fitting(value: Any, kind: Any, before: str = "") -> Any:
    """A value as a kind, or why it is not one."""
    try:
        return fitted(value, kind)
    except Misfit as e:
        where = e.where.removeprefix(".")
        reason = f"{where}: {e.reason}" if where else e.reason
        raise YamlError(line=0, column=0, reason=before + reason) from None


def parse(text: str, kind: Any = Any) -> Any:
    """Reads YAML as plain values, or as a kind."""
    found = Reader(text).documents()
    if len(found) > 1:
        reason = f"{len(found)} documents: `parse_all` reads them"
        raise YamlError(line=0, column=0, reason=reason)
    return fitting(found[0] if found else None, kind)


def parse_all(text: str, kind: Any = Any) -> list[Any]:
    """Reads every document of a text."""
    return [
        fitting(each, kind, f"document {i + 1}, ")
        for i, each in enumerate(Reader(text).documents())
    ]


def load(f: TextIO, kind: Any = Any) -> Any:
    """Reads the YAML of a file."""
    return parse(read_all(f), kind)


def is_plain(text: str) -> bool:
    """Whether every reader takes a text for one without quotes."""
    if not re.fullmatch(r"[/\w][\w ./+@:()=,;<>$*&!|%?'\"#^-]*", text):
        return False
    if text[-1] in " :" or ": " in text or " #" in text:
        return False
    words = ("true", "false", "yes", "no", "on", "off", "y", "n", "null")
    if text.lower() in words:
        return False
    digits = "[0-9+._: abcdefoxABCDEFOXTZtz-]*"
    return not re.fullmatch("[0-9]" + digits, text)


def written_text(text: str) -> str:
    """A text on one line, in quotes when it needs them."""
    if is_plain(text):
        return text
    out = json.dumps(text, ensure_ascii=False)
    bad = "[\x7f-\x9f\u2028\u2029\ufeff]"
    return re.sub(bad, lambda c: f"\\u{ord(c[0]):04x}", out)


def literal(text: str, depth: int) -> str | None:
    """A text of several lines after `|`, None when it cannot be."""
    if "\n" not in text or text[0] in " \n\t":
        return None
    if re.search("[\x00-\x08\x0b-\x1f\x7f-\x9f\u2028\u2029\ufeff]", text):
        return None
    if any(line and not line.strip() for line in text.split("\n")):
        return None
    head = "|-"
    if text.endswith("\n"):
        head = "|+" if text.endswith("\n\n") else "|"
        text = text[:-1]
    pad = "  " * max(depth, 1)
    lines = [pad + line if line else "" for line in text.split("\n")]
    return "\n".join([head, *lines]) + "\n"


def written(value: Any, depth: int) -> str:
    """A value after a key or a dash, to the end of its last line."""
    pad = "  " * depth
    if isinstance(value, list) and value:
        return pad.join("- " + written(each, depth + 1) for each in value)
    if isinstance(value, dict) and value:
        parts = []
        for name, each in value.items():
            holds = isinstance(each, (list, dict)) and each
            space = "\n" + pad + "  " if holds else " "
            inside = written(each, depth + 1)
            parts.append(f"{written_text(name)}:{space}{inside}")
        return pad.join(parts)
    if isinstance(value, str):
        return literal(value, depth) or written_text(value) + "\n"
    if isinstance(value, float) and value - value != 0:
        return {"inf": ".inf", "-inf": "-.inf"}.get(str(value), ".nan") + "\n"
    text = json.dumps(value)
    if isinstance(value, float) and "e" in text and "." not in text:
        text = text.replace("e", ".0e")
    return text + "\n"


def to_text(value: Any) -> str:
    """A value as YAML, two spaces for each level."""
    return written(to_value(value, finite=False), 0)


def dump(value: Any, to: TextIO | None = None) -> None:
    """Writes a value as YAML."""
    print(to_text(value), end="", file=to)
