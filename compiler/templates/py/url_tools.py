"""URLs, taken apart and put together."""

import re
from dataclasses import dataclass, replace
from typing import Any
from urllib.parse import parse_qs, quote, unquote

PATH_SIGNS = "/!$&'()*+,;=:@"
# Scheme, user with host and port, path, query, fragment.
PARTS = re.compile(
    r"(?:([A-Za-z][A-Za-z0-9+.-]*):)?(?://([^/?#]*))?"
    r"([^?#]*)(?:\?([^#]*))?(?:#(.*))?",
    re.DOTALL,
)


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
    found = PARTS.match(text)
    assert found is not None
    scheme, place, raw, query, fragment = found.groups("")
    scheme = scheme.lower()
    user, _, place = place.rpartition("@")
    if place.startswith("["):
        # An IPv6 address: its `:` are not the port's.
        host, _, port = place[1:].partition("]")
        port = port.removeprefix(":") if port.startswith(":") else ""
    else:
        host, _, port = place.partition(":")
        host = decode(host)
    if port and (re.fullmatch("[0-9]+", port) is None or int(port) > 65535):
        reason = "the port is not a number up to 65535"
        raise UrlError(text=text, reason=reason)
    schemes: dict[str, Scheme] = {
        "": SchemeRelative(),
        "http": SchemeHttp(),
        "https": SchemeHttps(),
    }
    path = decode(raw)
    kept = quote(path, safe=PATH_SIGNS) == raw
    well_written = r"(?:[\w.~/!$&'()*+,;=:@-]|%[0-9A-Fa-f]{2})*"
    if re.fullmatch(well_written, raw, re.ASCII) is None:
        kept = True
    return Url(
        scheme=schemes.get(scheme, SchemeOther(scheme)),
        user=decode(user),
        host=host.lower(),
        port=int(port) if port else None,
        path=path,
        query=decode_form(query),
        fragment=decode(fragment),
        raw_path="" if kept else raw,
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
    raw = path_text(u)
    if not u.host and raw.startswith("//"):
        out += "//"
    out += raw
    if u.query:
        out += "?" + encode_form(u.query)
    if u.fragment:
        out += "#" + quote(u.fragment, safe="/?!$&'()*+,;=:@")
    return out


def path_text(u: Url) -> str:
    """The path of a URL, with what needs it encoded."""
    if u.raw_path and decode(u.raw_path) == u.path:
        return u.raw_path
    return quote(u.path, safe=PATH_SIGNS)


def with_path(u: Url, raw: str) -> Url:
    """The same URL, with the path written so."""
    made = parse("http://x/" + raw.removeprefix("/"))
    slash = "/" if raw.startswith("/") else ""
    path = slash + made.path.removeprefix("/")
    raw_path = made.raw_path.removeprefix("/")
    kept = slash + raw_path if made.raw_path else ""
    return replace(u, path=path, raw_path=kept)


def without_dots(path: str) -> str:
    """A path without its `.` and `..` parts."""
    kept: list[str] = []
    parts = path.split("/")
    for part in parts:
        if part == "..":
            if len(kept) > 1 or (kept and kept[0]):
                kept.pop()
        elif part != ".":
            kept.append(part)
    if parts[-1] in (".", ".."):
        kept.append("")
    joined = "/".join(kept)
    if path.startswith("/") and not joined.startswith("/"):
        return "/" + joined
    return joined


def join(base: Url, link: str) -> Url:
    """The URL a link of a page leads to."""
    to = parse(link)
    raw = path_text(to)
    if to.scheme.name():
        return with_path(to, without_dots(raw))
    to.scheme = base.scheme
    if to.host:
        return with_path(to, without_dots(raw))
    to.user, to.host, to.port = base.user, base.host, base.port
    if not raw:
        query = to.query or base.query
        return replace(
            to, path=base.path, raw_path=base.raw_path, query=query
        )
    if not raw.startswith("/"):
        folder = path_text(base).rpartition("/")
        raw = folder[0] + folder[1] + raw
        if not folder[1] and base.host:
            raw = "/" + raw
    return with_path(to, without_dots(raw))
