"""Small functions Python has no short form for."""

import codecs
import copy
import getpass
import keyword
import math
import pathlib
import re
import struct
import sys
import time
from dataclasses import Field, dataclass, fields, is_dataclass
from enum import Enum
from typing import Any, NoReturn, TextIO

from std.io_tools import IoError

LIMITS = {
    "i8": (-(1 << 7), (1 << 7) - 1),
    "i16": (-(1 << 15), (1 << 15) - 1),
    "i32": (-(1 << 31), (1 << 31) - 1),
    "i64": (-(1 << 63), (1 << 63) - 1),
    "i128": (-(1 << 127), (1 << 127) - 1),
    "offset": (-(1 << 63), (1 << 63) - 1),
    "u8": (0, (1 << 8) - 1),
    "u16": (0, (1 << 16) - 1),
    "u32": (0, (1 << 32) - 1),
    "u64": (0, (1 << 64) - 1),
    "u128": (0, (1 << 128) - 1),
    "size": (0, (1 << 64) - 1),
}


@dataclass
class ParseError(Exception):
    """A text that is not a number."""

    text: str
    reason: str

    def __str__(self) -> str:
        return repr(self)


@dataclass
class FormatError(Exception):
    """A template that cannot be filled."""

    template: str
    reason: str

    def __str__(self) -> str:
        return repr(self)


class Side(Enum):
    """Which side of a text to strip."""

    Both = 1
    Start = 2
    End = 3


def embedded_bytes(name: str) -> bytearray:
    """A file that comes with the program, in its folder data."""
    path = pathlib.Path(__file__).parent.parent / "data" / name
    return bytearray(path.read_bytes())


def embedded_text(name: str) -> str:
    """The text of a file that comes with the program."""
    return embedded_bytes(name).decode()


def key_of(f: Field[Any]) -> str:
    """The name of a field in a file: `class` for `class_`, which Python asks
    for.
    """
    word = f.name.removesuffix("_")
    known = word if keyword.iskeyword(word) else f.name
    return f.metadata.get("key", known)


def panic(message: str) -> NoReturn:
    """Stops on a mistake of the program."""
    raise RuntimeError(message)


def target_os() -> str:
    """The system the program runs on."""
    names = {"win32": "windows", "darwin": "macos"}
    return names.get(sys.platform, "linux")


def quotient(a: int, b: int) -> int:
    """a / b rounded toward zero, where // rounds down."""
    result = abs(a) // abs(b)
    return result if (a < 0) == (b < 0) else -result


def remainder(a: int, b: int) -> int:
    """What quotient(a, b) leaves, with the sign of a."""
    result = abs(a) % abs(b)
    return -result if a < 0 else result


def from_start(index: int) -> int:
    """An index, refused below zero: Python would count from the end."""
    if index < 0:
        raise IndexError(f"index {index} is out of range")
    return index


def to_int(value: float, kind: str = "i64") -> int:
    """The number without its decimals, refused when kind cannot hold it."""
    result = int(value)
    low, high = LIMITS[kind]
    if not low <= result <= high:
        raise OverflowError(f"{value} does not fit in {kind}")
    return result


def checked_int(value: float, kind: str) -> int | None:
    """The same, None when it does not fit."""
    try:
        return to_int(value, kind)
    except (OverflowError, ValueError):
        return None


def checked_char(code: int) -> str | None:
    """The character of a code point, None when there is none."""
    if not 0 <= code <= 0x10FFFF or 0xD800 <= code <= 0xDFFF:
        return None
    return chr(code)


def wrap_int(value: int, kind: str) -> int:
    """The low bits of a number, read as a signed kind."""
    low, high = LIMITS[kind]
    return (value - low) % (high - low + 1) + low


def truncate_float(value: float, kind: str) -> int:
    """The number without its decimals, or the closest one kind holds."""
    low, high = LIMITS[kind]
    if value != value:
        return 0
    return int(max(low, min(high, value)))


def is_number(text: str, digits: str) -> bool:
    """Whether a text is made of these digits, after a sign or not."""
    body = text[1:] if text[:1] in ("-", "+") else text
    return bool(body) and all(c in digits for c in body.lower())


def parse_int(text: str, kind: str = "i64", base: int = 10) -> int:
    """Reads a whole number."""
    word = text.strip(" \t\r\n")
    if not 2 <= base <= 36:
        reason = f"the base {base} is not from 2 to 36"
        raise ParseError(text=text, reason=reason)
    prefix = {2: "0b", 8: "0o", 16: "0x"}.get(base)
    signed = word[:1] in ("-", "+")
    body = word[signed:].lower()
    if prefix is not None and body.startswith(prefix):
        word = word[:len(word) - len(body)] + body[2:]
    if not is_number(word, "0123456789abcdefghijklmnopqrstuvwxyz"[:base]):
        where = "" if base == 10 else f" in base {base}"
        empty = word[signed:] == ""
        reason = "no digits" if empty else f"not a whole number{where}"
        raise ParseError(text=text, reason=reason)
    result = int(word, base)
    low, high = LIMITS[kind]
    if result < low:
        reason = "below zero" if low == 0 else "too small"
        raise ParseError(text=text, reason=f"{reason} for `{kind}`")
    if result > high:
        raise ParseError(text=text, reason=f"too large for `{kind}`")
    return result


def parse_float(text: str) -> float:
    """Reads a number, neither infinite nor missing."""
    word = text.strip(" \t\r\n")
    digits = r"[-+]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][-+]?[0-9]+)?"
    if re.fullmatch(digits, word) is None:
        raise ParseError(text=text, reason="not a number")
    return float(word)


def round_f32(x: float) -> float:
    """The nearest number of 32 bits."""
    try:
        return struct.unpack("f", struct.pack("f", x))[0]
    except OverflowError:
        return math.copysign(math.inf, x)


def each_byte(error: UnicodeError) -> tuple[str, int]:
    """One U+FFFD for each byte that is not text."""
    assert isinstance(error, UnicodeDecodeError)
    return "\ufffd" * (error.end - error.start), error.end


def text_from_bytes(data: bytearray) -> str | None:
    """The text of UTF-8 bytes, None when they are not."""
    try:
        return bytes(data).decode()
    except UnicodeDecodeError:
        return None


def text_from_any_bytes(data: bytearray) -> str:
    """The text of any bytes, U+FFFD in place of what is not text."""
    codecs.register_error("each_byte", each_byte)
    return bytes(data).decode(errors="each_byte")


def find_text(text: str, part: str) -> int | None:
    """Where part starts in text, None when it is not there."""
    at = text.find(part)
    return None if at < 0 else at


def byte_slice(text: str, start: int, end: int) -> str:
    """The text between two of its UTF-8 bytes."""
    return text.encode()[start:end].decode()


def kebab_case(text: str) -> str:
    """DryRun as dry-run."""
    out = ""
    for i, c in enumerate(text):
        if "A" <= c <= "Z":
            out += ("-" if i > 0 else "") + c.lower()
        else:
            out += c
    return out


def quoted(text: str) -> str:
    """The text between double quotes, its special characters escaped."""
    names = {
        "\\": "\\\\",
        '"': '\\"',
        "\n": "\\n",
        "\t": "\\t",
        "\r": "\\r",
        "\0": "\\0",
    }
    out = ""
    for c in text:
        if c not in names and (c < " " or c == "\x7f"):
            out += f"\\x{ord(c):02x}"
        else:
            out += names.get(c, c)
    return f'"{out}"'


def fill_template(template: str, values: dict[str, str]) -> str:
    """The template with each {name} replaced by its value."""
    data = template.encode()
    out = bytearray()
    i = 0
    while i < len(data):
        c = data[i:i + 1]
        if c in (b"{", b"}") and data[i + 1:i + 2] == c:
            out += c
            i += 2
        elif c == b"{":
            end = data.find(b"}", i + 1)
            if end < 0:
                reason = f"the `{{` at byte {i} is never closed"
                raise FormatError(template=template, reason=reason)
            name = data[i + 1:end].decode()
            if name not in values:
                reason = f"no value for `{{{name}}}`"
                raise FormatError(template=template, reason=reason)
            out += values[name].encode()
            i = end + 1
        elif c == b"}":
            reason = f"the `}}` at byte {i} closes nothing"
            raise FormatError(template=template, reason=reason)
        else:
            out += c
            i += 1
    return out.decode()


def between(text: str, start: str, end: str) -> str | None:
    """What stands between start and the next end."""
    at = text.find(start)
    if at < 0:
        return None
    rest = text[at + len(start):]
    if end == "":
        return rest
    stop = rest.find(end)
    return None if stop < 0 else rest[:stop]


def listed(value: Any) -> Any:
    """Bytes as a list of numbers, inside other values too."""
    if isinstance(value, bytearray):
        return list(value)
    if isinstance(value, list):
        return [listed(each) for each in value]
    if isinstance(value, tuple):
        return tuple(listed(each) for each in value)
    return value


def index_of(items: Any, item: Any) -> int | None:
    """Where item is in a list, None when it is not there."""
    for i, each in enumerate(items):
        if each == item:
            return i
    return None


def pop_last(items: Any) -> Any:
    """Takes the last item out of a list, None when it is empty."""
    return items.pop() if items else None


def swap_items(items: Any, a: int, b: int) -> None:
    """Exchanges two items of a list."""
    items[a], items[b] = items[b], items[a]


def remove_item(items: Any, item: Any) -> bool:
    """Takes an item out of a set, and says whether it was there."""
    found = item in items
    items.discard(item)
    return found


def take_items(items: Any) -> Any:
    """What a collection holds, the collection left empty."""
    taken = copy.copy(items)
    items.clear()
    return taken


def take_field(owner: Any, name: str, empty: Any) -> Any:
    """What a field holds, an empty value left in its place."""
    taken = getattr(owner, name)
    setattr(owner, name, empty)
    return taken


class Ref:
    """A value a function changes for the one that calls it."""

    def __init__(self, value: Any) -> None:
        self.value = value


class FieldRef:
    """The same, for the field of an object."""

    def __init__(self, owner: Any, name: str) -> None:
        self.owner = owner
        self.name = name

    @property
    def value(self) -> Any:
        return getattr(self.owner, self.name)

    @value.setter
    def value(self, value: Any) -> None:
        setattr(self.owner, self.name, value)


class ItemRef:
    """The same, for an item of a list or a dict."""

    def __init__(self, items: Any, key: Any) -> None:
        self.items = items
        self.key = key

    @property
    def value(self) -> Any:
        return self.items[self.key]

    @value.setter
    def value(self, value: Any) -> None:
        self.items[self.key] = value


class OrderedSet:
    """A set that keeps its items in the order they were added."""

    def __init__(self, items: Any = ()) -> None:
        self.items = dict.fromkeys(items)

    def __class_getitem__(cls, item: Any) -> Any:
        return cls

    def __contains__(self, item: Any) -> bool:
        return item in self.items

    def __iter__(self) -> Any:
        return iter(self.items)

    def __len__(self) -> int:
        return len(self.items)

    def __eq__(self, other: object) -> bool:
        return isinstance(other, OrderedSet) and self.items == other.items

    def __repr__(self) -> str:
        if not self.items:
            return "set()"
        return "{" + ", ".join(repr(each) for each in self.items) + "}"

    def add(self, item: Any) -> None:
        self.items.setdefault(item)

    def discard(self, item: Any) -> None:
        self.items.pop(item, None)

    def clear(self) -> None:
        self.items.clear()

    def union(self, other: Any) -> OrderedSet:
        return OrderedSet([*self, *other])

    def intersection(self, other: Any) -> OrderedSet:
        return OrderedSet([each for each in self if each in other])


class Ordered:
    """The comparisons of a class that has a compare method."""

    def compare(self, other: Any) -> int:
        raise NotImplementedError

    def __lt__(self, other: Any) -> bool:
        return self.compare(other) < 0

    def __le__(self, other: Any) -> bool:
        return self.compare(other) <= 0

    def __gt__(self, other: Any) -> bool:
        return self.compare(other) > 0

    def __ge__(self, other: Any) -> bool:
        return self.compare(other) >= 0


class OrderedEnum(Enum):
    """An enum whose members compare in the order they are declared."""

    def __lt__(self, other: Any) -> bool:
        return self.value < other.value

    def __le__(self, other: Any) -> bool:
        return self.value <= other.value

    def __gt__(self, other: Any) -> bool:
        return self.value > other.value

    def __ge__(self, other: Any) -> bool:
        return self.value >= other.value


class Secret:
    """A text or bytes that are never shown by mistake."""

    def __init__(self, revealed: Any) -> None:
        self.revealed = revealed

    def __class_getitem__(cls, item: Any) -> Any:
        return cls

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Secret) and self.revealed == other.revealed

    def __repr__(self) -> str:
        return "***"


def field_of(item: Any, by: str) -> Any:
    """The field of an object, or the column of a dict."""
    if by == "":
        return item
    if isinstance(item, dict):
        return item.get(by)
    return getattr(item, by)


def check_field(values: Any, by: str) -> None:
    """Refuses the name of a field none of the items has."""
    names: list[str] = []
    for item in values:
        if isinstance(item, dict):
            names.extend(name for name in item if name not in names)
        else:
            names = [each.name for each in fields(item)]
    if values and by not in names:
        there = ", ".join(f"`{name}`" for name in names)
        panic(f"no field `{by}`: there are {there}")


def order_key(value: Any) -> tuple[Any, ...]:
    """None first, enums in the order of their cases, NaN last."""
    if value is None:
        return (0, 0)
    if isinstance(value, Enum):
        return (1, value.value)
    if isinstance(value, float) and value != value:
        return (2, 0)
    return (1, value)


def sort_by(values: Any, by: str = "", reverse: bool = False) -> Any:
    """A sorted copy, by one field of the items when by names it."""
    if by:
        check_field(values, by)
    out = copy.deepcopy(list(values))
    out.sort(key=lambda item: order_key(field_of(item, by)), reverse=reverse)
    return out


def tally(values: Any, by: str = "") -> Any:
    """How many times each value comes, the most frequent first."""
    if by:
        check_field(values, by)
    counts: list[tuple[Any, Any, int]] = []
    places: dict[Any, int] = {}
    for item in values:
        key = field_of(item, by)
        if key in places:
            first, same, times = counts[places[key]]
            counts[places[key]] = (first, same, times + 1)
        else:
            places[key] = len(counts)
            counts.append((copy.deepcopy(item), key, 1))
    counts.sort(key=lambda each: each[2], reverse=True)
    return [(first, times) for first, _, times in counts]


def unique(values: Any, by: str = "") -> Any:
    """The values without repeats, the first of each kept."""
    if by:
        check_field(values, by)
    seen: list[Any] = []
    out = []
    for item in values:
        key = field_of(item, by)
        if key not in seen:
            seen.append(key)
            out.append(copy.deepcopy(item))
    return out


def group(values: Any, by: str) -> Any:
    """The items by the text of one of their fields."""
    check_field(values, by)
    out: dict[str, list[Any]] = {}
    for item in values:
        name = str(field_of(item, by))
        out.setdefault(name, []).append(copy.deepcopy(item))
    return out


def batches(values: Any, count: int) -> Any:
    """The list cut into lists of count items."""
    if count == 0:
        panic("batches of 0 items")
    return [values[i:i + count] for i in range(0, len(values), count)]


def answer_of(text: str, kind: Any) -> Any:
    """An answer read as a kind."""
    if kind is str:
        return text
    if kind is bool:
        words = {"y": True, "yes": True, "true": True}
        words.update({"n": False, "no": False, "false": False})
        if text.lower() not in words:
            raise ParseError(text=text, reason="answer y or n")
        return words[text.lower()]
    if kind is int:
        return parse_int(text)
    if kind is float:
        return parse_float(text)
    names = {kebab_case(each.name): each for each in kind}
    if text.lower() not in names:
        reason = "answer one of " + ", ".join(names)
        raise ParseError(text=text, reason=reason)
    return names[text.lower()]


def answer_text(value: Any) -> str:
    """A default answer, as it would be typed."""
    if isinstance(value, bool):
        return "y" if value else "n"
    if isinstance(value, Enum):
        return kebab_case(value.name)
    return str(value)


def ask(
    prompt: str = "",
    default: Any = None,
    hidden: bool = False,
    kind: Any = str,
) -> Any:
    """Asks a question on the terminal until the answer fits kind."""
    question = prompt
    if default is not None and not hidden and answer_text(default):
        question += f"[{answer_text(default)}] "
    wrong = False
    while True:
        try:
            line = getpass.getpass(question) if hidden else input(question)
        except EOFError:
            print("")
            if default is not None and not wrong:
                return default
            reason = "nobody answered"
            raise IoError(path="<stdin>", reason=reason) from None
        text = line if hidden else line.strip()
        if text == "" and default is not None:
            return default
        try:
            return answer_of(text, kind)
        except ParseError as e:
            wrong = True
            print(f"{e.reason[:1].upper()}{e.reason[1:]}.")


def duration_text(seconds: float) -> str:
    """3 s, 2 min 05 s, 1 h 02 min."""
    s = int(seconds + 0.5)
    if s < 60:
        return f"{s} s"
    if s < 3600:
        return f"{s // 60} min {s % 60:02} s"
    return f"{s // 3600} h {s % 3600 // 60:02} min"


STARTED = {"at": 0.0}


def progress(done: int, total: int, label: str = "") -> None:
    """Shows how far a work is, on one line of the terminal."""
    now = time.monotonic()
    if STARTED["at"] == 0.0:
        STARTED["at"] = now
    spent = now - STARTED["at"]
    name = f"{label} " if label else ""
    if done >= total:
        STARTED["at"] = 0.0
    if not sys.stderr.isatty():
        if done >= total:
            text = f"{name}{done}/{total} in {duration_text(spent)}"
            print(text, file=sys.stderr)
        return
    share = 1.0 if done >= total else max(done, 0) / total
    full = int(share * 24)
    bar = "#" * full + "-" * (24 - full)
    line = f"{name}[{bar}] {share * 100:3.0f}%"
    if done >= total:
        line += f"  {duration_text(spent)}"
    elif done > 0:
        line += f"  {duration_text(spent / done * (total - done))} left"
    end = "\n" if done >= total else ""
    print(f"\r{line:<78}", end=end, file=sys.stderr, flush=True)


def cell(value: Any, width: int = 0) -> str:
    """One value of a table, on one line."""
    text = str(listed(value))
    text = "".join(" " if c < " " or c == "\x7f" else c for c in text)
    if 0 < width < len(text):
        return text[:width - 1] + "\u2026"
    return text


def hexadecimal(data: bytearray) -> list[str]:
    """Bytes in hexadecimal and as text, 16 to a line."""
    out = []
    for at in range(0, len(data), 16):
        part = data[at:at + 16]
        left = " ".join(f"{b:02x}" for b in part[:8])
        right = " ".join(f"{b:02x}" for b in part[8:])
        text = "".join(chr(b) if 32 <= b < 127 else "." for b in part)
        out.append(f"{at:08x}  {left:<23}  {right:<23}  {text}")
    return out


def table(names: list[str], rows: list[list[Any]], width: int) -> list[str]:
    """Rows in columns, numbers to the right."""
    texts = [[cell(each, width) for each in row] for row in rows]
    count = max([len(names), *(len(row) for row in rows)])
    sizes = []
    right = []
    for i in range(count):
        column = [row[i] for row in texts if i < len(row)]
        if names:
            column.append(names[i])
        sizes.append(max((len(each) for each in column), default=0))
        values = [row[i] for row in rows if i < len(row)]
        held = [each for each in values if each is not None and each != ""]
        numbers = [
            isinstance(each, (int, float)) and not isinstance(each, bool)
            for each in held
        ]
        right.append(bool(held) and all(numbers))
    lines = []
    if names:
        lines.append(names)
        lines.append(["-" * each for each in sizes])
    out = []
    for row in lines + texts:
        parts = [
            each.rjust(sizes[i]) if right[i] else each.ljust(sizes[i])
            for i, each in enumerate(row)
        ]
        out.append("  ".join(parts).rstrip())
    return out


def rows_of(items: Any) -> tuple[list[str], list[list[Any]]] | None:
    """The columns and the rows of a list that makes a table."""
    first = items[0]
    if isinstance(first, dict):
        names = list(dict.fromkeys(name for item in items for name in item))
        return names, [[item.get(n, "") for n in names] for item in items]
    own_text = hasattr(type(first).__repr__, "__wrapped__")
    if is_dataclass(first) and own_text:
        names = [each.name for each in fields(first)]
        return names, [[getattr(item, n) for n in names] for item in items]
    if isinstance(first, list):
        return [], items
    return None


def show(value: Any, to: TextIO | None = None, width: int = 60) -> None:
    """Writes a value for people to read: a table, or a line a field."""
    lines = []
    if isinstance(value, bytearray):
        lines = hexadecimal(value)
    elif isinstance(value, list):
        found = rows_of(value) if value else None
        if found is not None:
            lines = table(found[0], found[1], width)
        else:
            lines = [str(each) for each in value]
    elif isinstance(value, dict) or rows_of([value]) is not None:
        pairs = value
        if not isinstance(value, dict):
            pairs = {f.name: getattr(value, f.name) for f in fields(value)}
        size = max((len(str(name)) for name in pairs), default=0)
        for name, each in pairs.items():
            lines.append(f"{name:<{size}}  {cell(each)}")
    else:
        lines = [str(value)]
    for line in lines:
        print(line, file=to)
