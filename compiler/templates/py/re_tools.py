"""Regular expressions."""

import re
from dataclasses import dataclass


@dataclass
class PatternError(Exception):
    """A pattern that cannot be read, and where it goes wrong."""

    at: int
    reason: str

    def __str__(self) -> str:
        return repr(self)


class Match:
    """Where a pattern matched, and the text of its groups."""

    def __init__(self, found: re.Match[str]) -> None:
        self.found = found

    def __repr__(self) -> str:
        found = self.found
        texts = [each or "" for each in (found[0], *found.groups())]
        names = [""] * len(texts)
        for name, i in found.re.groupindex.items():
            names[i] = name
        place = f"first={found.start()}, last={found.end()}"
        return f"Match(texts={texts}, names={names}, {place})"

    def group(self, n: int = 0) -> str:
        return self.found.group(n) or ""

    def named(self, name: str) -> str:
        return self.found.group(name) or ""

    def start(self) -> int:
        return self.found.start()

    def end(self) -> int:
        return self.found.end()


def compiled(pattern: str) -> re.Pattern[str]:
    """A pattern whose classes are ASCII, $ being the very end."""
    text = pattern
    if not re.match(r"\(\?[is]*m", pattern):
        text = re.sub(r"(\\.|\[(?:\\.|[^\]])*\])|\$", end_of_text, pattern)
    # Letters outside ASCII have a case too.
    any_case = re.match(r"\(\?[ms]*i", pattern) is not None
    classes = re.search(r"\\[wdsbWDSB]", pattern) is not None
    try:
        return re.compile(text, 0 if any_case and not classes else re.ASCII)
    except re.error as e:
        raise PatternError(at=e.pos or 0, reason=e.msg) from None


def end_of_text(found: re.Match[str]) -> str:
    """The $ of Python also stands before a last line break."""
    return found.group(1) or r"\Z"


def search(pattern: str, text: str) -> Match | None:
    """The first match."""
    found = compiled(pattern).search(text)
    return None if found is None else Match(found)


def find_all(pattern: str, text: str) -> list[str]:
    """The text of every match."""
    return [each.group() for each in compiled(pattern).finditer(text)]


def matches(pattern: str, text: str) -> list[Match]:
    """Every match, with its groups."""
    return [Match(each) for each in compiled(pattern).finditer(text)]


def replace(pattern: str, text: str, new: str) -> str:
    """The text with every match replaced."""
    # Only `\\1` and `\\g<name>` mean something after a backslash.
    new = re.sub(r"\\(?![0-9g\\])", r"\\\\", new)
    try:
        return compiled(pattern).sub(new, text)
    except (re.error, IndexError) as e:
        raise PatternError(at=0, reason=str(e)) from None


def split(pattern: str, text: str) -> list[str]:
    """The parts between the matches."""
    out = []
    start = 0
    for found in compiled(pattern).finditer(text):
        if found.end() > found.start():
            out.append(text[start:found.start()])
            start = found.end()
    return [*out, text[start:]]
