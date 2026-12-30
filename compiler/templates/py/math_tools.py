"""Numbers."""

import math


def round(x: float) -> float:
    """The closest whole number, away from zero when in the middle."""
    if math.isnan(x) or math.isinf(x):
        return x
    return math.copysign(math.floor(abs(x) + 0.5), x)
