"""Connections to other machines, and from them."""

import contextlib
import os
import select
import socket as sockets
import ssl
import tempfile
import time
from dataclasses import dataclass
from typing import Any

from std.fs_tools import read_bytes
from std.io_tools import IoError, io_errors


class Connection:
    """A connection read and written as a file, closed when it goes."""

    def __init__(self, socket: sockets.socket, name: str) -> None:
        self.socket = socket
        self.name = name
        self.buffer: Any = socket.makefile("rwb")

    def write(self, text: str) -> int:
        with io_errors(self.name):
            self.buffer.write(text.encode())
            self.buffer.flush()
        return len(text)

    def readline(self) -> str:
        """A line and its end, nothing once the other side has left."""
        return self.buffer.readline().decode()

    def read(self, count: int = -1) -> str:
        """So many characters, or all that comes."""
        if count < 0:
            return self.buffer.read().decode()
        out = ""
        while len(out) < count:
            held = self.buffer.read(1)
            if not held:
                break
            while held[0] >= 0xC0 and len(held) < 2 + (held[0] >= 0xE0) + (
                held[0] >= 0xF0
            ):
                held += self.buffer.read(1)
            out += held.decode()
        return out

    def flush(self) -> None:
        self.buffer.flush()

    def close(self) -> None:
        with contextlib.suppress(OSError, ValueError):
            self.buffer.close()
        self.socket.close()

    def __del__(self) -> None:
        if hasattr(self, "buffer"):
            self.close()


class Listener:
    """A port open for connections, closed when it goes."""

    def __init__(
        self,
        socket: sockets.socket,
        address: str,
        timeout: float,
        context: ssl.SSLContext | None,
    ) -> None:
        self.socket = socket
        self.address = address
        self.timeout = timeout or None
        self.context = context
        socket.settimeout(self.timeout)

    def __del__(self) -> None:
        self.socket.close()


@dataclass
class Certificate:
    """A certificate and its private key, both PEM."""

    cert: bytearray
    key: bytearray


def check_address(host: str, port: int) -> str:
    """The address as text, refused when no machine can have it."""
    if "\0" in host:
        raise IoError(path=host, reason="a name holds no zero byte")
    if not 0 <= port <= 65535:
        reason = f"the port {port} is not between 0 and 65535"
        raise IoError(path=f"{host}:{port}", reason=reason)
    return f"{host}:{port}"


def connect(host: str, port: int, timeout: float = 0.0) -> Any:
    """A connection to a machine."""
    address = check_address(host, port)
    with io_errors(address):
        made = sockets.create_connection((host, port), timeout or None)
        return Connection(made, address)


def connect_tls(
    host: str,
    port: int,
    timeout: float = 0.0,
    verify: bool = True,
    authority: Certificate | None = None,
) -> Any:
    """The same, encrypted: the server must show a certificate."""
    address = check_address(host, port)
    context = ssl.create_default_context()
    if authority is not None:
        context = ssl.create_default_context(cadata=authority.cert.decode())
    if not verify:
        context.check_hostname = False
        context.verify_mode = ssl.CERT_NONE
    with io_errors(address):
        plain = sockets.create_connection((host, port), timeout or None)
        try:
            made = context.wrap_socket(plain, server_hostname=host)
        except OSError:
            plain.close()
            raise
        return Connection(made, address)


def listen(host: str, port: int, timeout: float = 0.0) -> Listener:
    """Waits for connections on a port."""
    return opened(host, port, timeout, None)


def opened(
    host: str, port: int, timeout: float, context: ssl.SSLContext | None
) -> Listener:
    """A listener, whose connections are encrypted with a context."""
    address = check_address(host, port)
    family = sockets.AF_INET6 if ":" in host else sockets.AF_INET
    with io_errors(address):
        made = sockets.create_server((host, port), family=family)
        return Listener(made, address, timeout, context)


def tls_context(cert: bytearray, key: bytearray) -> ssl.SSLContext:
    """What a server shows to its clients."""
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    # Python reads them from a file only.
    f, path = tempfile.mkstemp()
    try:
        os.write(f, bytes(cert + b"\n" + key))
        os.close(f)
        context.load_cert_chain(path)
    finally:
        os.remove(path)
    return context


def listen_tls(
    host: str, port: int, certificate: Certificate, timeout: float = 0.0
) -> Listener:
    """Waits for encrypted connections, showing a certificate."""
    with io_errors(f"{host}:{port}"):
        context = tls_context(certificate.cert, certificate.key)
    return opened(host, port, timeout, context)


def load_certificate(cert: str, key: str) -> Certificate:
    """The certificate and key of two PEM files, that go together."""
    made = Certificate(cert=read_bytes(cert), key=read_bytes(key))
    with io_errors(cert):
        tls_context(made.cert, made.key)
    return made


def accept(listener: Listener) -> Any:
    """Waits for the next client."""
    with io_errors(listener.address):
        made, peer = listener.socket.accept()
    return accepted(listener, made, f"{peer[0]}:{peer[1]}")


def accepted(listener: Listener, made: sockets.socket, peer: str) -> Any:
    """The connection of a client, encrypted if the listener is."""
    made.settimeout(listener.timeout)
    if listener.context is not None:
        with io_errors(peer):
            made = listener.context.wrap_socket(made, server_side=True)
    return Connection(made, peer)


class Waiting:
    """The clients that have come and said nothing yet."""

    def __init__(self) -> None:
        self.clients: list[tuple[sockets.socket, str, float]] = []


def accept_speaking(
    listener: Listener, waiting: Waiting, seconds: float
) -> Any:
    """The next client to speak, None if none did."""
    now = time.monotonic()
    late = listener.timeout
    while waiting.clients and (
        len(waiting.clients) > 50
        or (late is not None and now - waiting.clients[0][2] > late)
    ):
        waiting.clients.pop(0)[0].close()
    held = [listener.socket, *(each[0] for each in waiting.clients)]
    with io_errors(listener.address):
        ready = select.select(held, [], [], seconds)[0]
        for i, (made, peer, _) in enumerate(waiting.clients):
            if made in ready:
                del waiting.clients[i]
                return accepted(listener, made, peer)
        if listener.socket in ready:
            made, peer = listener.socket.accept()
            name = f"{peer[0]}:{peer[1]}"
            waiting.clients.append((made, name, time.monotonic()))
    return None


class Socket:
    """A UDP socket, closed when it goes."""

    def __init__(self, socket: sockets.socket, address: str) -> None:
        self.socket = socket
        self.address = address

    def __del__(self) -> None:
        self.socket.close()


def udp(host: str, port: int, timeout: float = 0.0) -> Socket:
    """A UDP socket on a port, 0 for any free one."""
    address = check_address(host, port)
    family = sockets.AF_INET6 if ":" in host else sockets.AF_INET
    with io_errors(address):
        made = sockets.socket(family, sockets.SOCK_DGRAM)
        made.settimeout(timeout or None)
        made.bind((host, port))
        return Socket(made, address)


def send(socket: Socket, data: bytearray, host: str, port: int) -> None:
    """Sends bytes as one message."""
    with io_errors(check_address(host, port)):
        socket.socket.sendto(data, (host, port))


def receive(socket: Socket) -> tuple[bytearray, str]:
    """Waits for the next message, and says who sent it."""
    with io_errors(socket.address):
        data, peer = socket.socket.recvfrom(65536)
        return bytearray(data), f"{peer[0]}:{peer[1]}"
