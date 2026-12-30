"""Threads, and what they share."""

import queue
import threading
import time
from collections.abc import Callable
from typing import Any


class Thread:
    """A function running beside the others."""

    def __init__(self, function: Callable[..., Any], values: Any) -> None:
        self.result: Any = None
        self.error: BaseException | None = None
        self.function = function
        self.thread = threading.Thread(target=self.work, args=values)
        self.thread.start()

    def work(self, *values: Any) -> None:
        """Keeps what the function gives, for join."""
        try:
            self.result = self.function(*values)
        except BaseException as e:
            self.error = e

    def join(self) -> Any:
        """Waits for the function, and gives its result."""
        self.thread.join()
        if self.error is not None:
            raise self.error
        return self.result


def spawn(function: Callable[..., Any], *values: Any) -> Thread:
    """Starts a function in a thread of its own."""
    return Thread(function, values)


class Scope:
    """Threads the end of a block waits for."""

    def __init__(self) -> None:
        self.threads: list[Thread] = []

    def __enter__(self) -> Scope:
        return self

    def __exit__(self, *error: object) -> None:
        for thread in self.threads:
            thread.join()

    def spawn(self, function: Callable[..., Any], *values: Any) -> Thread:
        thread = Thread(function, values)
        self.threads.append(thread)
        return thread


class Line:
    """The messages of a channel, and how many senders are left."""

    def __init__(self) -> None:
        self.messages: queue.SimpleQueue[Any] = queue.SimpleQueue()
        self.lock = threading.Lock()
        self.senders = 0


class Sender:
    """The end of a channel messages are sent from."""

    def __init__(self, line: Line) -> None:
        self.line = line
        with line.lock:
            line.senders += 1

    def send(self, message: Any) -> None:
        self.line.messages.put((message,))

    def copy(self) -> Sender:
        return Sender(self.line)

    def __del__(self) -> None:
        with self.line.lock:
            self.line.senders -= 1
            if self.line.senders == 0:
                self.line.messages.put(None)


class Receiver:
    """The end of a channel messages come from."""

    def __init__(self, line: Line) -> None:
        self.line = line

    def is_ready(self) -> bool:
        """Whether receive would not wait."""
        return not self.line.messages.empty()

    def receive(self) -> Any:
        """The next message, None once every sender is gone."""
        message = self.line.messages.get()
        if message is None:
            self.line.messages.put(None)
            return None
        return message[0]


def channel() -> tuple[Sender, Receiver]:
    """The two ends of a new channel."""
    line = Line()
    return Sender(line), Receiver(line)


def select(
    receivers: list[Receiver], timeout: float | None = None
) -> tuple[int, Any]:
    """The first receiver with a message, and the message; past the timeout,
    their count and None.
    """
    end = None if timeout is None else time.monotonic() + timeout
    while True:
        for i, each in enumerate(receivers):
            if each.is_ready():
                return i, each.receive()
        if end is not None and time.monotonic() >= end:
            return len(receivers), None
        time.sleep(0.0005)


class Atomic:
    """A number several threads change."""

    def __init__(self, value: Any) -> None:
        self.value = value
        self.lock = threading.Lock()

    def load(self) -> Any:
        return self.value

    def exchange(self, value: Any) -> Any:
        with self.lock:
            old = self.value
            self.value = value
            return old

    def store(self, value: Any) -> None:
        self.exchange(value)

    def add(self, value: Any) -> Any:
        with self.lock:
            self.value += value
            return self.value - value

    def sub(self, value: Any) -> Any:
        with self.lock:
            self.value -= value
            return self.value + value

    def compare_exchange(self, expected: Any, value: Any) -> Any:
        with self.lock:
            same = self.value == expected
            if same:
                self.value = value
            return same


class Mutex:
    """A value one thread at a time reaches, inside with."""

    def __init__(self, value: Any) -> None:
        self.value = value
        self.lock = threading.Lock()

    def __enter__(self) -> Any:
        self.lock.acquire()
        return self.value

    def __exit__(self, *error: object) -> None:
        self.lock.release()
