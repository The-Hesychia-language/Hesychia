"""A text read piece by piece."""

import string
from dataclasses import dataclass
from enum import Enum


@dataclass
class ScanError(Exception):
    """A text that is not what was expected, and where."""

    line: int
    column: int
    reason: str

    def __str__(self) -> str:
        return repr(self)


class Class(Enum):
    """Kinds of characters."""

    Digit = string.digits
    HexDigit = string.hexdigits
    Letter = string.ascii_letters
    Word = string.ascii_letters + string.digits + "_"
    Space = string.whitespace


class Scanner:
    """A text, and where reading it has come to."""

    def __init__(self, text: str) -> None:
        self.text = text
        self.at = 0

    def at_end(self) -> bool:
        return self.at >= len(self.text)

    def next_is(self, word: str) -> bool:
        return self.text.startswith(word, self.at)

    def peek(self) -> str:
        return self.text[self.at:self.at + 1]

    def next(self) -> str:
        taken = self.peek()
        self.at += len(taken)
        return taken

    def eat(self, word: str) -> bool:
        found = self.next_is(word)
        if found:
            self.at += len(word)
        return found

    def expect(self, word: str) -> None:
        if not self.eat(word):
            raise self.error(f"expected `{word}`")

    def skip_space(self) -> None:
        self.take_while(Class.Space)

    def take_while(self, class_: Class) -> str:
        start = self.at
        while not self.at_end() and self.text[self.at] in class_.value:
            self.at += 1
        return self.text[start:self.at]

    def take_until(self, stop: str) -> str:
        start = self.at
        found = self.text.find(stop, start)
        self.at = len(self.text) if found < 0 else found
        return self.text[start:self.at]

    def take_except(self, chars: str) -> str:
        start = self.at
        while not self.at_end() and self.text[self.at] not in chars:
            self.at += 1
        return self.text[start:self.at]

    def mark(self) -> int:
        return self.at

    def since(self, start: int) -> str:
        return self.text[start:self.at]

    def rest(self) -> str:
        return self.text[self.at:]

    def line(self) -> int:
        return self.text.count("\n", 0, self.at) + 1

    def column(self) -> int:
        return self.at - self.text.rfind("\n", 0, self.at)

    def error(self, reason: str) -> ScanError:
        return self.error_at(self.at, reason)

    def error_at(self, start: int, reason: str) -> ScanError:
        line = self.text.count("\n", 0, start) + 1
        column = start - self.text.rfind("\n", 0, start)
        return ScanError(line=line, column=column, reason=reason)


def over(text: str) -> Scanner:
    """A scanner at the start of a text."""
    return Scanner(text)
