"""Moments, durations and dates."""

import re
import time
from dataclasses import dataclass
from datetime import datetime, timezone
from enum import Enum


class Unit(Enum):
    """Units of time, by their length in nanoseconds."""

    H = 3_600_000_000_000
    M = 60_000_000_000
    S = 1_000_000_000
    Ms = 1_000_000
    Us = 1_000
    Ns = 1


class Zone(Enum):
    """Where the hour of a date is read."""

    Utc = 1
    Local = 2


@dataclass
class TimeError(Exception):
    """A text that is not a date."""

    reason: str

    def __str__(self) -> str:
        return repr(self)


@dataclass
class Date:
    """A day and a time."""

    year: int
    month: int
    day: int
    hour: int
    minute: int
    second: int

    def __repr__(self) -> str:
        day = f"{self.year}/{self.month:02}/{self.day:02}"
        return f"{day} {self.hour:02}:{self.minute:02}:{self.second:02}"


def elapsed(start: float, unit: Unit = Unit.S) -> float:
    """The time since a moment of time.monotonic()."""
    return (time.monotonic() - start) * 1_000_000_000 / unit.value


def timestamp(unit: Unit = Unit.S) -> float:
    """The time since 1 January 1970, UTC."""
    return time.time() * 1_000_000_000 / unit.value


def sleep(duration: float, unit: Unit = Unit.S) -> None:
    """Waits."""
    time.sleep(max(duration, 0) * unit.value / 1_000_000_000)


def date(t: float | None = None, zone: Zone = Zone.Utc) -> Date:
    """The date of a timestamp, by default now."""
    at = time.time() if t is None else t
    d = datetime.fromtimestamp(at // 1, timezone.utc)
    if zone == Zone.Local:
        d = d.astimezone()
    return Date(d.year, d.month, d.day, d.hour, d.minute, d.second)


def format(t: float, format: str, zone: Zone = Zone.Utc) -> str:
    """A timestamp written as yyyy-mm-dd HH:MM:SS says."""
    d = date(t, zone)
    values = {
        "m": d.month,
        "d": d.day,
        "H": d.hour,
        "M": d.minute,
        "S": d.second,
    }
    out = ""
    for part in re.findall("y+|m+|d+|H+|M+|S+|Y+|D+|[^ymdHMSYD]", format):
        if part == "yyyy":
            out += f"{d.year:04}"
        elif part == "yy":
            out += f"{d.year % 100:02}"
        elif part[0] in values and len(part) <= 2:
            out += f"{values[part[0]]:0{len(part)}}"
        elif part[0] in "yYDmdHMS":
            reason = (
                f"`{format}` is not a format: it takes `yyyy` or `yy`, `mm`, "
                "`dd` for the date, `HH`, `MM`, `SS` for the time"
            )
            raise TimeError(reason=reason)
        else:
            out += part
    return out


def day_pattern(format: str) -> str:
    """The regular expression of the dates a format writes."""
    out = ""
    for part in re.findall("y+|m+|d+|[^ymd]", format.lower()):
        if part[0] not in "ymd":
            out += re.escape(part)
        elif len(part) == 1:
            out += f"(?P<{part[0]}>[0-9]{{1,2}})"
        else:
            out += f"(?P<{part[0]}>[0-9]{{{len(part)}}})"
    return out


CLOCK = (
    r"(?:[Tt ](?P<H>\d\d?):(?P<M>\d\d)(?::(?P<S>\d\d(?:[.,]\d+)?))?"
    r" ?(?P<zone>Z|z|[+-](?:[01]\d|2[0-3])(?::?[0-5]\d)?)?)?"
)


def parse(text: str, format: str = "") -> float:
    """The timestamp of a date, with a time after it or not."""
    day = r"(?P<y>\d{4})([-/.])(?P<m>\d{1,2})\2(?P<d>\d{1,2})"
    if format:
        day = day_pattern(format)
    try:
        found = re.fullmatch(day + CLOCK, text.strip(), re.ASCII)
    except re.error:
        reason = f"`{format}` is not a format of dates"
        raise TimeError(reason=reason) from None
    if found is None:
        raise TimeError(reason=f"`{text}` is not a date")
    if not {"y", "m", "d"} <= found.groupdict().keys():
        raise TimeError(reason=f"`{format}` is not a format of dates")
    year = int(found["y"])
    if len(found["y"]) == 2:
        year += 1900 if year >= 69 else 2000
    seconds = float((found["S"] or "0").replace(",", "."))
    # The end of a day may be written 24:00.
    late = found["H"] == "24" and found["M"] == "00" and seconds == 0
    try:
        moment = datetime(
            year,
            int(found["m"]),
            int(found["d"]),
            0 if late else int(found["H"] or 0),
            int(found["M"] or 0),
            int(seconds),
            tzinfo=timezone.utc,
        )
    except ValueError:
        reason = f"`{text}` is not a date: there is no such day"
        raise TimeError(reason=reason) from None
    shift = 0
    if found["zone"] and found["zone"] not in "Zz":
        digits = found["zone"][1:].replace(":", "").ljust(4, "0")
        shift = int(digits[:2]) * 3600 + int(digits[2:]) * 60
        if found["zone"][0] == "-":
            shift = -shift
    whole = moment.timestamp() + (86400 if late else 0)
    return whole + seconds % 1 - shift


def days_to(year: int, month: int, day: int) -> int:
    """The days from 1 January 1970 to a date."""
    return datetime(year, month, day).toordinal() - 719163
