"""Digests, and comparisons in constant time."""

import hashlib
import hmac as python_hmac
from enum import Enum

from std.io_tools import io_errors


class Algo(Enum):
    """Hash functions, by their name in hashlib."""

    Sha256 = "sha256"
    Sha384 = "sha384"
    Sha512 = "sha512"
    Blake2b = "blake2b"


def hash(data: bytearray, algo: Algo) -> bytearray:
    """The digest of bytes."""
    return bytearray(hashlib.new(algo.value, data).digest())


def hash_file(path: str, algo: Algo) -> bytearray:
    """The digest of a file."""
    digest = hashlib.new(algo.value)
    with io_errors(path), open(path, "rb") as f:
        while chunk := f.read(1 << 20):
            digest.update(chunk)
    return bytearray(digest.digest())


def hmac(key: bytearray, data: bytearray, algo: Algo) -> bytearray:
    """The keyed digest of bytes."""
    return bytearray(python_hmac.digest(key, data, algo.value))


def equal(a: bytearray, b: bytearray) -> bool:
    """Whether two digests are the same, in constant time."""
    return python_hmac.compare_digest(a, b)
