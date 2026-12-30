"""Search by meaning, with the vectors a server gives to texts."""

import math
import struct
from dataclasses import dataclass, field
from enum import Enum, auto
from typing import Any

from std.ai_llm_tools import LlmError
from std.ai_llm_tools import Model as Served
from std.fs_tools import read_bytes, write_bytes
from std.helpers import Secret

BATCH = 32


class Kind(Enum):
    """What a text is: one to find, or a question."""

    Document = auto()
    Query = auto()


class Model(Served):
    """A model of embeddings, by its name on its server."""

    def dim(self) -> int:
        """How many numbers a vector holds: only the vectors tell."""
        return 0

    def vectors(self, texts: list[str]) -> list[list[float]]:
        """The vectors of texts, asked together, each of length 1."""
        body = {"model": self.name, "input": texts}
        answer = self.post("/embeddings", body)
        out: list[list[float]] = [[] for _ in texts]
        for i, item in enumerate(answer.get("data") or []):
            place = item.get("index", i)
            if 0 <= place < len(texts):
                out[place] = unit(item.get("embedding") or [])
        if any(not v or len(v) != len(out[0]) for v in out):
            reason = "did not give a vector for each text"
            raise LlmError(reason=f"{self.base}/embeddings {reason}")
        return out


def connect(
    base: str, name: str, key: Secret | None = None, timeout: float = 300.0
) -> Model:
    """The model a server knows by a name."""
    return Model(base, name, key, timeout)


def unit(v: list[Any]) -> list[float]:
    """A vector divided by its length."""
    length = math.sqrt(sum(x * x for x in v))
    return [x / length for x in v] if length else [float(x) for x in v]


def vector(
    model: Model, text: str, kind: Kind = Kind.Document, task: str = ""
) -> list[float]:
    """The vector of a text."""
    if kind == Kind.Query and task:
        text = f"Instruct: {task}\nQuery:{text}"
    return model.vectors([text])[0]


def similarity(a: list[float], b: list[float]) -> float:
    """How close two vectors point, from -1 to 1."""
    if len(a) != len(b):
        said = f"similarity of vectors of {len(a)} and {len(b)} numbers"
        raise RuntimeError(said)
    lengths = math.hypot(*a) * math.hypot(*b)
    return sum(x * y for x, y in zip(a, b)) / lengths if lengths else 0.0


@dataclass
class Index:
    """The vectors of texts, in the order they were added."""

    model: int
    vectors: list[list[float]] = field(default_factory=list)

    def __len__(self) -> int:
        return len(self.vectors)


@dataclass
class Hit:
    """A text a search found: its position, and how close it is."""

    position: int
    score: float


def identity(model: Model) -> int:
    """A number that tells models apart, by their name."""
    h = 14695981039346656037
    for b in model.name.encode():
        h = (h ^ b) * 1099511628211 & 0xFFFFFFFFFFFFFFFF
    return h


def index(model: Model, texts: list[str]) -> Index:
    """The index of texts, in their order."""
    out = Index(identity(model))
    for start in range(0, len(texts), BATCH):
        for v in model.vectors(texts[start:start + BATCH]):
            put(out, v)
    return out


def put(index: Index, v: list[float]) -> None:
    """Adds a vector, of as many numbers as the others."""
    if index.vectors and len(v) != len(index.vectors[0]):
        reason = f"a vector of {len(v)} numbers, in an index of"
        raise LlmError(reason=f"{reason} {len(index.vectors[0])}")
    index.vectors.append(v)


def same_model(model: Model, index: Index) -> None:
    """Refuses an index another model made."""
    if index.model != identity(model):
        raise LlmError(reason="the index was made with another model")


def add(model: Model, index: Index, text: str) -> None:
    """Adds a text after those of an index."""
    same_model(model, index)
    put(index, vector(model, text))


def search(
    model: Model, index: Index, query: str, count: int = 5, task: str = ""
) -> list[Hit]:
    """The texts of an index closest to a question, the closest first."""
    same_model(model, index)
    q = vector(model, query, Kind.Query, task)
    if index.vectors and len(q) != len(index.vectors[0]):
        reason = f"the question has a vector of {len(q)} numbers"
        reason += f", the index of {len(index.vectors[0])}"
        raise LlmError(reason=reason)
    hits = [
        Hit(i, sum(x * y for x, y in zip(q, v)))
        for i, v in enumerate(index.vectors)
    ]
    hits.sort(key=lambda hit: -hit.score)
    return hits[:count]


def save(index: Index, path: str) -> None:
    """Writes an index to a file."""
    dim = len(index.vectors[0]) if index.vectors else 0
    out = bytearray(b"HSYINDEX")
    out += struct.pack("<4Q", 1, index.model, dim, dim * len(index.vectors))
    for v in index.vectors:
        out += struct.pack(f"<{dim}f", *v)
    write_bytes(path, out)


def load_index(model: Model, path: str) -> Index:
    """The index a file holds, made with the same model."""
    data = read_bytes(path)
    if len(data) < 40 or data[:8] != b"HSYINDEX":
        raise LlmError(reason=f"{path} is not a saved index")
    version, made_by, dim, count = struct.unpack("<4Q", data[8:40])
    if version != 1:
        raise LlmError(reason=f"{path}: an index of another version")
    if made_by != identity(model):
        raise LlmError(reason=f"{path} was made with another model")
    if len(data) != 40 + count * 4 or (count and (not dim or count % dim)):
        raise LlmError(reason=f"{path} is damaged")
    numbers = struct.unpack(f"<{count}f", data[40:])
    rows = range(0, count, dim or 1)
    return Index(made_by, [[*numbers[at:at + dim]] for at in rows])
