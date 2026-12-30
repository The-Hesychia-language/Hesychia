"""Numbers that sum up others."""

import math
from dataclasses import dataclass
from typing import Any


@dataclass
class StatsError(Exception):
    """Values that have no such summary, and why."""

    reason: str

    def __str__(self) -> str:
        return repr(self)


def numbers(values: Any) -> list[float]:
    """The values as floats, checked."""
    if not values:
        raise StatsError(reason="no values")
    for i, value in enumerate(values):
        if value != value:
            raise StatsError(reason=f"not a number, at {i}")
    return [float(value) for value in values]


def mean_of(values: list[float]) -> float:
    """The exact sum over the count."""
    return math.fsum(values) / len(values)


def at_share(ordered: list[float], q: float) -> float:
    """The value under which a share q of the values is."""
    place = q * (len(ordered) - 1)
    under = int(place)
    part = place - under
    if part == 0:
        return ordered[under]
    return ordered[under] + (ordered[under + 1] - ordered[under]) * part


def mean(values: Any) -> float:
    """The average."""
    return mean_of(numbers(values))


def median(values: Any) -> float:
    """The value in the middle."""
    return quantile(values, 0.5)


def quantile(values: Any, q: float) -> float:
    """The value under which a share q is, as numpy gives it."""
    if not 0 <= q <= 1:
        raise StatsError(reason=f"a quantile is from 0 to 1, not {q}")
    return at_share(sorted(numbers(values)), q)


def deviation(values: Any, whole: bool = False) -> float:
    """The standard deviation, of a sample unless whole."""
    x = numbers(values)
    if len(x) < 2 and not whole:
        reason = "the deviation of a sample needs two values"
        raise StatsError(reason=reason)
    middle = mean_of(x)
    squares = [(v - middle) ** 2 for v in x]
    return math.sqrt(math.fsum(squares) / (len(x) - (0 if whole else 1)))


def correlation(a: Any, b: Any) -> float:
    """How two series go together, from -1 to 1 (Pearson)."""
    if len(a) != len(b):
        reason = f"{len(a)} values and {len(b)}: a correlation needs as many"
        raise StatsError(reason=reason)
    x = numbers(a)
    y = numbers(b)
    x_mean = mean_of(x)
    y_mean = mean_of(y)
    both = [(p - x_mean) * (q - y_mean) for p, q in zip(x, y)]
    x_total = math.fsum((p - x_mean) ** 2 for p in x)
    y_total = math.fsum((q - y_mean) ** 2 for q in y)
    spread = math.sqrt(x_total * y_total)
    if spread in (0, math.inf):
        spread = math.sqrt(x_total) * math.sqrt(y_total)
    if spread == 0:
        reason = "a series whose values are all the same has no correlation"
        raise StatsError(reason=reason)
    return max(-1.0, min(1.0, math.fsum(both) / spread))


def winsorized_mean(values: Any, cut: float = 0.05) -> float:
    """The mean once the extremes are brought back to a quantile."""
    if not 0 <= cut < 0.5:
        reason = f"`cut` is from 0 to under 0.5, not {cut}"
        raise StatsError(reason=reason)
    x = sorted(numbers(values))
    low = at_share(x, cut)
    high = at_share(x, 1 - cut)
    return mean_of([max(low, min(high, v)) for v in x])
