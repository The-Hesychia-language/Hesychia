"""Requests to web servers."""

import http.cookiejar
import ssl
import urllib.error
import urllib.request
from dataclasses import dataclass, field
from enum import Enum
from typing import Any

from std.helpers import Secret, text_from_any_bytes
from std.json_tools import JsonError, parse, to_text

FORM = "application/x-www-form-urlencoded"


class Status:
    """The status of an answer: one class for each common one."""


@dataclass
class StatusOther(Status):
    code: int

    def __repr__(self) -> str:
        return f"Status.Other(code={self.code})"


@dataclass
class StatusOk(Status):
    def __repr__(self) -> str:
        return "Status.Ok"


@dataclass
class StatusCreated(Status):
    def __repr__(self) -> str:
        return "Status.Created"


@dataclass
class StatusNoContent(Status):
    def __repr__(self) -> str:
        return "Status.NoContent"


@dataclass
class StatusMovedPermanently(Status):
    def __repr__(self) -> str:
        return "Status.MovedPermanently"


@dataclass
class StatusFound(Status):
    def __repr__(self) -> str:
        return "Status.Found"


@dataclass
class StatusNotModified(Status):
    def __repr__(self) -> str:
        return "Status.NotModified"


@dataclass
class StatusBadRequest(Status):
    def __repr__(self) -> str:
        return "Status.BadRequest"


@dataclass
class StatusUnauthorized(Status):
    def __repr__(self) -> str:
        return "Status.Unauthorized"


@dataclass
class StatusForbidden(Status):
    def __repr__(self) -> str:
        return "Status.Forbidden"


@dataclass
class StatusNotFound(Status):
    def __repr__(self) -> str:
        return "Status.NotFound"


@dataclass
class StatusTooManyRequests(Status):
    def __repr__(self) -> str:
        return "Status.TooManyRequests"


@dataclass
class StatusServerError(Status):
    def __repr__(self) -> str:
        return "Status.ServerError"


@dataclass
class StatusBadGateway(Status):
    def __repr__(self) -> str:
        return "Status.BadGateway"


@dataclass
class StatusUnavailable(Status):
    def __repr__(self) -> str:
        return "Status.Unavailable"


STATUSES: dict[int, type[Status]] = {
    200: StatusOk,
    201: StatusCreated,
    204: StatusNoContent,
    301: StatusMovedPermanently,
    302: StatusFound,
    304: StatusNotModified,
    400: StatusBadRequest,
    401: StatusUnauthorized,
    403: StatusForbidden,
    404: StatusNotFound,
    429: StatusTooManyRequests,
    500: StatusServerError,
    502: StatusBadGateway,
    503: StatusUnavailable,
}


@dataclass
class HttpError(Exception):
    """A request that got no answer, or not the one expected."""

    url: str
    reason: str
    status: Status | None = None

    def __str__(self) -> str:
        return repr(self)


@dataclass
class Response:
    """What a server answered, header names in lowercase."""

    status: Status
    headers: dict[str, str] = field(default_factory=dict)
    final_url: str = ""
    body: bytearray = field(default_factory=bytearray)


class Verb(Enum):
    """What a request asks for."""

    Get = "GET"
    Post = "POST"
    Put = "PUT"
    Patch = "PATCH"
    Delete = "DELETE"


def code(status: Status) -> int:
    """The number of a status."""
    if isinstance(status, StatusOther):
        return status.code
    return next(n for n, each in STATUSES.items() if type(status) is each)


def status_of(n: int) -> Status:
    """The status of a number."""
    return STATUSES[n]() if n in STATUSES else StatusOther(n)


def header(response: Response, name: str) -> str | None:
    """The value of a header, by its name in any case."""
    return response.headers.get(name.lower())


def media_type(response: Response) -> str:
    """What the body is: text/html."""
    value = header(response, "content-type") or ""
    return value.split(";")[0].strip().lower()


class Redirects(urllib.request.HTTPRedirectHandler):
    """Follows so many redirects; the credentials stay behind."""

    def __init__(self, most: int) -> None:
        self.max_redirections = most
        self.max_repeats = most

    def redirect_request(
        self, req: Any, fp: Any, code: Any, msg: Any, headers: Any, newurl: Any
    ) -> Any:
        if self.max_redirections <= 0:
            return None
        made = super().redirect_request(req, fp, code, msg, headers, newurl)
        if made is not None and made.host != req.host:
            made.remove_header("Authorization")
        return made


class Session:
    """Requests that share headers and cookies."""

    def __init__(self) -> None:
        self.headers: dict[str, str] = {}
        self.cookies = http.cookiejar.CookieJar()

    def send(
        self,
        verb: str,
        address: str,
        body: bytearray | None,
        content_type: str,
        headers: dict[str, str] | None,
        timeout: float,
        redirects: int,
        limit: int,
        verify: bool,
    ) -> Response:
        """One request, and its answer."""
        if not address.startswith(("http://", "https://")):
            reason = "only http:// and https:// addresses are taken"
            raise HttpError(url=address, reason=reason)
        names = {"User-Agent": "hesychia-http", "Accept": "*/*"}
        names.update(self.headers)
        names.update(headers or {})
        if body is not None:
            names["Content-Type"] = content_type
        context = ssl.create_default_context()
        if not verify:
            context.check_hostname = False
            context.verify_mode = ssl.CERT_NONE
        opener = urllib.request.build_opener(
            urllib.request.HTTPSHandler(context=context),
            urllib.request.HTTPCookieProcessor(self.cookies),
            Redirects(redirects),
        )
        data = None if body is None else bytes(body)
        try:
            request = urllib.request.Request(
                address, data=data, headers=names, method=verb
            )
            try:
                answer = opener.open(request, timeout=timeout)
            except urllib.error.HTTPError as e:
                answer = e
            with answer:
                found = bytearray(answer.read(limit + 1))
                held: dict[str, str] = {}
                for name, value in answer.headers.items():
                    key = name.lower()
                    held[key] = f"{held[key]}, {value}" if key in held else (
                        value
                    )
        except urllib.error.URLError as e:
            raise HttpError(url=address, reason=str(e.reason)) from None
        except (OSError, ValueError) as e:
            raise HttpError(url=address, reason=str(e)) from None
        if len(found) > limit:
            reason = f"the body is over {limit} bytes"
            raise HttpError(url=address, reason=reason)
        status = status_of(answer.status or 0)
        return Response(status, held, answer.url or address, found)

    def get(
        self,
        address: str,
        headers: dict[str, str] | None = None,
        timeout: float = 10.0,
        redirects: int = 5,
        limit: int = 52428800,
        verify: bool = True,
    ) -> Response:
        return self.send(
            "GET", address, None, FORM, headers,
            timeout, redirects, limit, verify,
        )

    def post(
        self,
        address: str,
        body: bytearray,
        content_type: str = FORM,
        headers: dict[str, str] | None = None,
        timeout: float = 10.0,
        redirects: int = 5,
        limit: int = 52428800,
        verify: bool = True,
    ) -> Response:
        return self.send(
            "POST", address, body, content_type, headers,
            timeout, redirects, limit, verify,
        )

    def put(
        self,
        address: str,
        body: bytearray,
        content_type: str = FORM,
        headers: dict[str, str] | None = None,
        timeout: float = 10.0,
        redirects: int = 5,
        limit: int = 52428800,
        verify: bool = True,
    ) -> Response:
        return self.send(
            "PUT", address, body, content_type, headers,
            timeout, redirects, limit, verify,
        )

    def patch(
        self,
        address: str,
        body: bytearray,
        content_type: str = FORM,
        headers: dict[str, str] | None = None,
        timeout: float = 10.0,
        redirects: int = 5,
        limit: int = 52428800,
        verify: bool = True,
    ) -> Response:
        return self.send(
            "PATCH", address, body, content_type, headers,
            timeout, redirects, limit, verify,
        )

    def delete(
        self,
        address: str,
        headers: dict[str, str] | None = None,
        timeout: float = 10.0,
        redirects: int = 5,
        limit: int = 52428800,
        verify: bool = True,
    ) -> Response:
        return self.send(
            "DELETE", address, None, FORM, headers,
            timeout, redirects, limit, verify,
        )

    def close(self) -> None:
        """Nothing is kept open between requests."""


def get(address: str, *args: Any, **options: Any) -> Response:
    """The answer to a GET."""
    return Session().get(address, *args, **options)


def post(
    address: str, body: bytearray, *args: Any, **options: Any
) -> Response:
    """The answer to a POST."""
    return Session().post(address, body, *args, **options)


def put(
    address: str, body: bytearray, *args: Any, **options: Any
) -> Response:
    """The answer to a PUT."""
    return Session().put(address, body, *args, **options)


def patch(
    address: str, body: bytearray, *args: Any, **options: Any
) -> Response:
    """The answer to a PATCH."""
    return Session().patch(address, body, *args, **options)


def delete(address: str, *args: Any, **options: Any) -> Response:
    """The answer to a DELETE."""
    return Session().delete(address, *args, **options)


def call(
    address: str,
    send: Any = None,
    verb: Verb | None = None,
    key: Secret | None = None,
    headers: dict[str, str] | None = None,
    timeout: float = 10.0,
    redirects: int = 5,
    limit: int = 52428800,
    verify: bool = True,
    kind: Any = Any,
) -> Any:
    """Asks an API that speaks JSON, and reads its answer as a kind."""
    names = {"Accept": "application/json", **(headers or {})}
    if key is not None:
        names.setdefault("Authorization", f"Bearer {key.revealed}")
    sent = send is not None and send != []
    how = verb or (Verb.Post if sent else Verb.Get)
    if sent and how in (Verb.Get, Verb.Delete):
        reason = f"a {how.value} sends nothing: leave `send` out"
        raise HttpError(url=address, reason=reason)
    body = bytearray(to_text(send).encode()) if sent else None
    answer = Session().send(
        how.value, address, body, "application/json", names,
        timeout, redirects, limit, verify,
    )
    text = text_from_any_bytes(answer.body)
    n = code(answer.status)
    if not 200 <= n <= 299:
        said = text.strip()[:300]
        reason = f"answered {n}: {said}" if said else f"answered {n}"
        raise HttpError(answer.final_url, reason, answer.status)
    if kind is str:
        return text
    if kind is Any and text.strip() == "":
        return None
    try:
        return parse(text, kind)
    except JsonError as e:
        reason = f"the answer is not the one expected: {e.reason}"
        raise HttpError(answer.final_url, reason, answer.status) from None
