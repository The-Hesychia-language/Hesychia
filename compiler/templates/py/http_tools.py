"""Requests to web servers."""

import contextlib
import http.client
import http.cookiejar
import ssl
import sys
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Callable
from dataclasses import dataclass, field
from enum import Enum
from typing import Any

from std.helpers import Secret, text_from_any_bytes
from std.io_tools import IoError, io_errors
from std.json_tools import JsonError, parse, to_text
from std.log_tools import error as log_error
from std.net_tools import Waiting, accept_speaking, listen
from std.os_tools import stopping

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
        if body is not None or verb in ("POST", "PUT", "PATCH"):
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
                if redirects and e.code in (301, 302, 303, 307, 308):
                    if e.headers.get("location"):
                        reason = f"more than {redirects} redirects"
                        raise HttpError(url=address, reason=reason) from None
                answer = e
            with answer:
                most = None if limit >= sys.maxsize else limit + 1
                found = bytearray(answer.read(most))
                held: dict[str, str] = {}
                for name, value in answer.headers.items():
                    key = name.lower()
                    held[key] = f"{held[key]}, {value}" if key in held else (
                        value
                    )
        except urllib.error.URLError as e:
            raise HttpError(url=address, reason=str(e.reason)) from None
        except http.client.BadStatusLine as e:
            reason = f"not an HTTP answer: {e.line.strip()}"
            raise HttpError(url=address, reason=reason) from None
        except (http.client.HTTPException, OSError, ValueError) as e:
            reason = str(e) or "the connection closed before its answer"
            raise HttpError(url=address, reason=reason) from None
        if len(found) <= limit and getattr(answer, "length", 0):
            reason = "the connection closed before the end of the body"
            raise HttpError(url=address, reason=reason)
        if len(found) > limit:
            reason = f"the body is larger than {limit} bytes"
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


@dataclass
class Request:
    """What a client asks, header names in lowercase."""

    verb: str
    path: str
    query: dict[str, list[str]]
    headers: dict[str, str]
    body: bytearray


def broken(reason: str) -> IoError:
    """A request that breaks the rules of HTTP."""
    return IoError(path="", reason=reason)


def receive(conn: Any, limit: int = 52428800) -> Request | None:
    """The request that comes on a connection, None if there is none."""
    try:
        return read_request(conn, limit)
    except IoError as e:
        large = e.reason.startswith("the body is larger")
        respond(
            conn, bytearray(e.reason.encode()), "text/plain; charset=utf-8",
            StatusOther(413) if large else StatusBadRequest(),
        )
        # Closed on bytes not read, the client would not see its answer.
        with contextlib.suppress(OSError):
            for _ in range(16):
                if not conn.buffer.read1(65536):
                    break
        raise


def read_request(conn: Any, limit: int) -> Request | None:
    """The same, refused by an IoError."""
    with io_errors(conn.name):
        first = b""
        with contextlib.suppress(TimeoutError):
            first = conn.buffer.readline(65537)
        if not first:
            return None
        line = first.decode("utf-8", "replace").rstrip("\r\n")
        parts = line.split(" ")
        if len(parts) != 3 or not parts[2].startswith("HTTP/1."):
            raise broken(f"not an HTTP/1 request: {line}")
        if not parts[1].startswith("/"):
            raise broken(f"not an HTTP/1 request: {line}")
        try:
            message = http.client.parse_headers(conn.buffer)
        except http.client.HTTPException as e:
            raise broken(f"these headers are not read: {e}") from None
        headers: dict[str, str] = {}
        for name, value in message.items():
            key = name.lower()
            held = [headers[key]] if key in headers else []
            headers[key] = ", ".join([*held, value])
        address = urllib.parse.urlsplit("http://localhost" + parts[1])
        body = read_body(conn, headers, limit)
    query = urllib.parse.parse_qs(address.query, keep_blank_values=True)
    path = urllib.parse.unquote(address.path)
    return Request(parts[0], path, query, headers, body)


def read_body(conn: Any, headers: dict[str, str], limit: int) -> bytearray:
    """The bytes after the headers, by their length or in chunks."""
    coding = headers.get("transfer-encoding")
    length = headers.get("content-length", "0")
    if coding is not None and "content-length" in headers:
        raise broken("both `Content-Length` and `Transfer-Encoding`")
    if coding is not None and coding.lower() != "chunked":
        raise broken(f"`{coding}` is not read, only `chunked`")
    if not (length.isascii() and length.isdigit()):
        raise broken(f"`{length}` is not a length")
    too_large = f"the body is larger than {limit} bytes"
    if int(length) > limit:
        raise broken(too_large)
    if headers.get("expect", "").lower() == "100-continue":
        conn.buffer.write(b"HTTP/1.1 100 Continue\r\n\r\n")
        conn.buffer.flush()
    out = bytearray()
    if coding is None:
        out += conn.buffer.read(int(length))
        if len(out) < int(length):
            raise broken("the body is cut")
        return out
    while True:
        size = conn.buffer.readline(1024).split(b";")[0].strip()
        try:
            count = int(size, 16)
        except ValueError:
            raise broken("the body is cut") from None
        if count < 0 or len(out) + count > limit:
            raise broken(too_large)
        out += conn.buffer.read(count)
        conn.buffer.readline(1024)
        if count == 0:
            return out


def respond(
    conn: Any,
    body: bytearray,
    content_type: str = "text/html; charset=utf-8",
    status: Status | None = None,
    headers: dict[str, str] | None = None,
) -> None:
    """Answers the request that came on a connection."""
    n = code(status or StatusOk())
    words = "Content Too Large" if n == 413 else (
        http.client.responses.get(n, "Other")
    )
    lines = [f"HTTP/1.1 {n} {words}", "Connection: close"]
    if n not in (204, 304):
        lines += [
            f"Content-Type: {content_type}", f"Content-Length: {len(body)}"
        ]
    written = ("content-type", "content-length", "connection")
    for name, value in (headers or {}).items():
        if name.lower() in (*written, "transfer-encoding"):
            reason = "cannot be given: `respond` writes it itself"
            raise broken(f"the header `{name}` {reason}")
        if "\r" in name + value or "\n" in name + value:
            reason = "holds a character that would break the answer"
            raise broken(f"the header `{name}`, or its value, {reason}")
        lines.append(f"{name}: {value}")
    head = "\r\n".join(lines) + "\r\n\r\n"
    with io_errors(conn.name):
        conn.buffer.write(head.encode())
        if n not in (204, 304):
            conn.buffer.write(body)
        conn.buffer.flush()


def is_local(request: Request) -> bool:
    """Whether a request comes from this machine, not another site's page."""
    host = request.headers.get("host", "").lower()
    name = host.rpartition(":")[0] if not host.endswith("]") else host
    known = {"localhost", "127.0.0.1", "[::1]"}
    origin = request.headers.get("origin")
    ours = origin is None or origin.lower() == "http://" + host
    return ours and (host in known or name in known)


def serv(
    answer: Callable[[Request], Any],
    port: int,
    host: str = "127.0.0.1",
    timeout: float = 5.0,
    limit: int = 52428800,
) -> None:
    """Answers the requests that come to a port, one at a time, with what a
    function gives for each.
    """
    listener = listen(host, port, timeout)
    local = host in ("127.0.0.1", "localhost", "::1")
    waiting = Waiting()
    while not stopping():
        conn = None
        # A client that breaks the rules ends its own request only.
        with contextlib.suppress(IoError):
            conn = accept_speaking(listener, waiting, 0.5)
            request = None if conn is None else receive(conn, limit)
            if request is None:
                continue
            if local and not is_local(request):
                said = bytearray(b"this server answers its own machine only")
                plain = "text/plain; charset=utf-8"
                respond(conn, said, plain, StatusForbidden())
                continue
            respond(conn, *answered(answer, request))


def answered(answer: Callable[[Request], Any], request: Request) -> Any:
    """What a function gives for a request, as respond takes it."""
    plain = "text/plain; charset=utf-8"
    try:
        value = answer(request)
    except Exception as e:
        where = f"{request.verb} {request.path}"
        log_error(f"no answer to {where}", {"raised": str(e)})
        said = bytearray(b"Internal Server Error")
        return said, plain, StatusServerError()
    if value is None:
        return bytearray(b"not found"), plain, StatusNotFound()
    if isinstance(value, str):
        return (bytearray(value.encode()),)
    if isinstance(value, Response):
        left_out = ("content-length", "connection", "transfer-encoding")
        others = {
            name: each for name, each in value.headers.items()
            if name.lower() not in (*left_out, "content-type")
        }
        kinds = [
            each for name, each in value.headers.items()
            if name.lower() == "content-type"
        ]
        kind = kinds[0] if kinds else "text/html; charset=utf-8"
        return value.body, kind, value.status, others
    return bytearray(to_text(value).encode()), "application/json"
