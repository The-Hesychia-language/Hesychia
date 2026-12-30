"""URLs, taken apart and put together."""

import re
from dataclasses import dataclass, replace
from typing import Any
from urllib.parse import parse_qs, quote, unquote, urljoin, urlsplit

PATH_SIGNS = "/!$&'()*+,;=:@"


@dataclass
class UrlError(Exception):
    """A port that is not a number, or is above 65535."""

    text: str
    reason: str

    def __str__(self) -> str:
        return repr(self)


class Scheme:
    """The scheme of a URL."""

    def name(self) -> str:
        """As a URL writes it, "" for a link without one."""
        if isinstance(self, SchemeOther):
            return self.value
        return type(self).__name__.removeprefix("Scheme").lower()


@dataclass
class SchemeHttp(Scheme):
    def __repr__(self) -> str:
        return "Scheme.Http"


@dataclass
class SchemeHttps(Scheme):
    def __repr__(self) -> str:
        return "Scheme.Https"


@dataclass
class SchemeOther(Scheme):
    value: str

    def __repr__(self) -> str:
        return f"Scheme.Other(name={self.value!r})"


@dataclass
class SchemeRelative(Scheme):
    def name(self) -> str:
        return ""

    def __repr__(self) -> str:
        return "Scheme.Relative"


@dataclass
class Url:
    """The parts of a URL, decoded."""

    scheme: Scheme
    user: str
    host: str
    port: int | None
    path: str
    query: dict[str, list[str]]
    fragment: str
    raw_path: str


def encode(text: str) -> str:
    """A text made safe to put in a URL."""
    return quote(text, safe="")


def decode(text: str) -> str:
    """A text with each %XX as the character it stands for."""
    try:
        return unquote(text, errors="strict")
    except UnicodeDecodeError:
        return text


def encode_form(fields: dict[str, Any]) -> str:
    """Pairs as a query or a form writes them."""
    pairs = []
    for name, value in fields.items():
        for each in value if isinstance(value, list) else [value]:
            pairs.append(f"{encode(name)}={encode(each)}")
    return "&".join(pairs)


def decode_form(text: str) -> dict[str, list[str]]:
    """The pairs of a query or a form."""
    return parse_qs(text, keep_blank_values=True)


def parse(text: str) -> Url:
    """The parts of the URL written in a text."""
    try:
        parts = urlsplit(text)
        port = parts.port
    except ValueError:
        reason = "the port is not a number up to 65535"
        raise UrlError(text=text, reason=reason) from None
    schemes: dict[str, Scheme] = {
        "": SchemeRelative(),
        "http": SchemeHttp(),
        "https": SchemeHttps(),
    }
    path = decode(parts.path)
    kept = quote(path, safe=PATH_SIGNS) == parts.path
    well_written = r"(?:[\w.~/!$&'()*+,;=:@-]|%[0-9A-Fa-f]{2})*"
    if re.fullmatch(well_written, parts.path, re.ASCII) is None:
        kept = True
    return Url(
        scheme=schemes.get(parts.scheme, SchemeOther(parts.scheme)),
        user=decode(parts.netloc.rpartition("@")[0]),
        host=decode(parts.hostname or ""),
        port=port,
        path=path,
        query=decode_form(parts.query),
        fragment=decode(parts.fragment),
        raw_path="" if kept else parts.path,
    )


def to_text(u: Url) -> str:
    """The URL of these parts, with what needs it encoded."""
    out = ""
    if u.scheme.name():
        out += u.scheme.name() + ":"
    if u.host:
        out += "//"
        if u.user:
            out += quote(u.user, safe="!$&'()*+,;=:") + "@"
        out += f"[{u.host}]" if ":" in u.host else encode(u.host)
        if u.port is not None:
            out += f":{u.port}"
    raw = u.raw_path
    if not raw or decode(raw) != u.path:
        raw = quote(u.path, safe=PATH_SIGNS)
    if not u.host and raw.startswith("//"):
        out += "//"
    out += raw
    if u.query:
        out += "?" + encode_form(u.query)
    if u.fragment:
        out += "#" + quote(u.fragment, safe="/?!$&'()*+,;=:@")
    return out


def join(base: Url, link: str) -> Url:
    """The URL a link of a page leads to."""
    return parse(urljoin(to_text(replace(base, fragment="")), link))
