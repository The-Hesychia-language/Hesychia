"""Other programs, and the environment."""

import os
import shutil
import signal
import subprocess
import threading
import time
from dataclasses import dataclass
from typing import Any

from std.helpers import Secret
from std.io_tools import IoError


@dataclass
class Output:
    """What a program wrote, and its exit code."""

    code: int
    out: bytearray
    err: bytearray


def set_env(name: str, value: str) -> None:
    """Sets an environment variable."""
    if name == "" or "=" in name:
        reason = "an environment variable's name is not empty and has no `=`"
        raise IoError(path=name, reason=reason)
    os.environ[name] = value
    if name == "TZ" and hasattr(time, "tzset"):
        time.tzset()


def secret(name: str, keep: bool = False) -> Secret | None:
    """A key of the environment, taken out of it unless keep."""
    value = os.environ.get(name) if keep else os.environ.pop(name, None)
    return None if value is None else Secret(value)


def finish(
    command: list[str], cwd: str, input: str, timeout: float, capture: bool
) -> subprocess.CompletedProcess[bytes]:
    """Runs a program to its end."""
    if not command:
        reason = "a program to run needs its name"
        raise IoError(path="", reason=reason)
    print(end="", flush=True)
    try:
        return subprocess.run(
            command,
            cwd=cwd or None,
            input=input.encode() if input else None,
            timeout=timeout or None,
            capture_output=capture,
        )
    except subprocess.TimeoutExpired:
        raise IoError(path=command[0], reason="timed out") from None
    except OSError as e:
        if cwd and not os.path.isdir(cwd):
            raise IoError(path=cwd, reason="no such folder") from None
        reason = e.strerror or str(e)
        if isinstance(e, FileNotFoundError):
            reason = "no such program"
        raise IoError(path=command[0], reason=reason) from None
    except ValueError:
        reason = "an argument of a program holds no zero byte"
        raise IoError(path=command[0], reason=reason) from None


def exit_code(code: int) -> int:
    """An exit code, 128 and more for a program a signal ended."""
    return 128 - code if code < 0 else code


def run(
    command: list[str], cwd: str = "", input: str = "", timeout: float = 0.0
) -> int:
    """Runs a program, and gives its exit code."""
    ran = finish(command, cwd, input, timeout, False)
    return exit_code(ran.returncode)


def output(
    command: list[str], cwd: str = "", input: str = "", timeout: float = 0.0
) -> Output:
    """Runs a program, and gives what it wrote."""
    ran = finish(command, cwd, input, timeout, True)
    return Output(
        code=exit_code(ran.returncode),
        out=bytearray(ran.stdout),
        err=bytearray(ran.stderr),
    )


class Process:
    """A program running beside this one."""

    def __init__(self, name: str, started: subprocess.Popen[str]) -> None:
        self.name = name
        self.started = started
        self.input: Any = started.stdin
        self.out: Any = started.stdout

    def is_running(self) -> bool:
        return self.started.poll() is None

    def close_input(self) -> None:
        self.input.close()

    def wait(self, timeout: float = 0.0) -> int:
        """Closes the program's input, and waits for its end."""
        self.close_input()
        try:
            return exit_code(self.started.wait(timeout or None))
        except subprocess.TimeoutExpired:
            raise IoError(path=self.name, reason="timed out") from None

    def stop(self, grace: float = 5.0) -> int:
        """Asks the program to end, then ends it."""
        if self.is_running():
            self.started.terminate()
            try:
                self.started.wait(grace)
            except subprocess.TimeoutExpired:
                self.started.kill()
        return exit_code(self.started.wait())

    def read_some(self) -> bytearray:
        """The next bytes the program writes."""
        return bytearray(self.out.buffer.read1(4096))

    def __del__(self) -> None:
        self.stop()


def start(
    command: list[str], cwd: str = "", merge_errors: bool = False
) -> Process:
    """Starts a program, and goes on without waiting for it."""
    try:
        started = subprocess.Popen(
            command,
            cwd=cwd or None,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT if merge_errors else None,
            encoding="utf-8",
            errors="replace",
        )
    except OSError as e:
        reason = e.strerror or str(e)
        if isinstance(e, FileNotFoundError):
            reason = "no such program"
        raise IoError(path=command[0], reason=reason) from None
    started.stdin.reconfigure(line_buffering=True)
    return Process(command[0], started)


STOPPING = {"asked": False, "watched": False}


def ask_to_stop(number: int, frame: object) -> None:
    """Remembers the signal; a second Ctrl-C ends the program."""
    STOPPING["asked"] = True
    signal.signal(signal.SIGINT, signal.default_int_handler)


def stopping() -> bool:
    """Whether the program was asked to stop, by SIGTERM or Ctrl-C."""
    alone = threading.current_thread() is threading.main_thread()
    if alone and not STOPPING["watched"]:
        STOPPING["watched"] = True
        signal.signal(signal.SIGINT, ask_to_stop)
        signal.signal(signal.SIGTERM, ask_to_stop)
    return STOPPING["asked"]


def which(name: str) -> str | None:
    """The path of the program a name starts."""
    return shutil.which(name)
