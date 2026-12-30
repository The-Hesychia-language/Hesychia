"""Bytes as text."""

import base64
import binascii
from dataclasses import dataclass
from enum import Enum
from typing import Any


@dataclass
class BinaryError(Exception):
    """Bytes that are not what they should be, and where."""

    at: int
    reason: str

    def __str__(self) -> str:
        return repr(self)


class Order(Enum):
    """Which byte of a number comes first."""

    Little = "little"
    Big = "big"


class Alphabet(Enum):
    """The two alphabets of base64."""

    Standard = 1
    Url = 2


def number(
    data: bytearray, at: int, count: int, order: Any, signed: bool = False
) -> int:
    """The number written in count bytes."""
    if at + count > len(data):
        raise BinaryError(at=at, reason="past the end of the data")
    part = data[at:at + count]
    return int.from_bytes(part, order.value, signed=signed)


def written(value: int, count: int, order: Any) -> bytes:
    """A number in count bytes."""
    try:
        return value.to_bytes(count, order.value, signed=value < 0)
    except OverflowError:
        reason = f"{value} does not fit in {count} bytes"
        raise BinaryError(at=0, reason=reason) from None


def read_u8(data: bytearray, at: int) -> int:
    return number(data, at, 1, Order.Little)


def read_u16(data: bytearray, at: int, order: Order) -> int:
    return number(data, at, 2, order)


def read_u32(data: bytearray, at: int, order: Order) -> int:
    return number(data, at, 4, order)


def read_u64(data: bytearray, at: int, order: Order) -> int:
    return number(data, at, 8, order)


def read_i16(data: bytearray, at: int, order: Order) -> int:
    return number(data, at, 2, order, True)


def read_i32(data: bytearray, at: int, order: Order) -> int:
    return number(data, at, 4, order, True)


def put(data: bytearray, at: int, part: bytes) -> None:
    """Writes bytes over those already there."""
    if at + len(part) > len(data):
        raise BinaryError(at=at, reason="past the end of the data")
    data[at:at + len(part)] = part


def put_u16(data: bytearray, at: int, value: int, order: Order) -> None:
    put(data, at, written(value, 2, order))


def put_u32(data: bytearray, at: int, value: int, order: Order) -> None:
    put(data, at, written(value, 4, order))


def put_u64(data: bytearray, at: int, value: int, order: Order) -> None:
    put(data, at, written(value, 8, order))


def push_u16(out: bytearray, value: int, order: Order) -> None:
    out.extend(written(value, 2, order))


def push_u32(out: bytearray, value: int, order: Order) -> None:
    out.extend(written(value, 4, order))


def push_u64(out: bytearray, value: int, order: Order) -> None:
    out.extend(written(value, 8, order))


def fill(byte: int, count: int) -> bytearray:
    """The same byte, count times."""
    return bytearray([byte]) * count


def pad(data: bytearray, length: int, byte: int) -> bytearray:
    """The bytes, made as long as length."""
    return data + fill(byte, max(0, length - len(data)))


def slice(data: bytearray, start: int, end: int) -> bytearray:
    """The bytes between two places, which must be there."""
    if start > end or end > len(data):
        raise BinaryError(at=start, reason="past the end of the data")
    return data[start:end]


def to_hex(data: bytearray) -> str:
    """Two digits a byte."""
    return data.hex()


def from_hex(text: str) -> bytearray:
    """The bytes of a hexadecimal text."""
    try:
        return bytearray(binascii.unhexlify(text))
    except ValueError as e:
        raise BinaryError(at=0, reason=str(e)) from None


def to_base64(
    data: bytearray, alphabet: Alphabet = Alphabet.Standard
) -> str:
    """Bytes in base64, without = at the end for URLs."""
    if alphabet == Alphabet.Url:
        return base64.urlsafe_b64encode(data).decode().rstrip("=")
    return base64.b64encode(data).decode()


def from_base64(text: str) -> bytearray:
    """The bytes of a base64 text, of either alphabet."""
    plain = "".join(text.split()).rstrip("=")
    plain = plain.replace("-", "+").replace("_", "/")
    plain += "=" * (-len(plain) % 4)
    try:
        return bytearray(base64.b64decode(plain, validate=True))
    except ValueError as e:
        raise BinaryError(at=0, reason=str(e)) from None
