"""Checks for the functions tests share."""

from typing import Any


def expect(condition: bool) -> None:
    """Fails unless condition holds."""
    assert condition


def equal(a: Any, b: Any) -> None:
    """Fails unless the two values are the same, and shows them."""
    assert a == b, f"{a!r} != {b!r}"
