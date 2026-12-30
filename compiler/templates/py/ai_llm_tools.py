"""Language models served behind the API of OpenAI."""

import json
import types
import typing
import urllib.error
import urllib.request
from dataclasses import MISSING, dataclass, fields, is_dataclass
from enum import Enum, auto
from typing import Any, TextIO

from std.helpers import Secret, kebab_case, key_of
from std.json_tools import JsonError, from_value
from std.json_tools import parse as parse_json
from std.json_tools import to_text


@dataclass
class LlmError(Exception):
    """A model that cannot answer, and why."""

    reason: str

    def __str__(self) -> str:
        return repr(self)


class Device(Enum):
    """Where a model runs: here, on its server only."""

    Remote = auto()


class Role(Enum):
    """Who speaks in a conversation."""

    System = auto()
    User = auto()
    Assistant = auto()
    Call = auto()
    Tool = auto()

    def __repr__(self) -> str:
        return str(self)


@dataclass
class Message:
    """What one says in a conversation."""

    role: Role
    text: str


class Reply:
    """What a model answers when it has tools: words, or a call."""


@dataclass
class ReplyText(Reply):
    text: str


@dataclass
class ReplyCall(Reply):
    tool: Any


class Model:
    """A model of a server, by its name there."""

    def __init__(
        self, base: str, name: str, key: Secret | None, timeout: float
    ) -> None:
        self.base = base.rstrip("/")
        self.name = name
        self.key = key
        self.timeout = timeout

    def device(self) -> Device:
        return Device.Remote

    def device_name(self) -> str:
        return self.base

    def context(self) -> int:
        """How many tokens it reads: only its server knows."""
        return 0

    def ask(self, path: str, body: dict[str, Any]) -> Any:
        """Sends JSON, and gives the answer still to read."""
        headers = {"Content-Type": "application/json"}
        if self.key is not None:
            headers["Authorization"] = f"Bearer {self.key.revealed}"
        url = self.base + path
        data = json.dumps(body, ensure_ascii=False).encode()
        request = urllib.request.Request(url, data=data, headers=headers)
        try:
            return urllib.request.urlopen(request, timeout=self.timeout)
        except urllib.error.HTTPError as e:
            text = e.read().decode("utf-8", "replace")
            raise refusal(url, e.code, text) from None
        except urllib.error.URLError as e:
            raise LlmError(reason=f"{url}: {e.reason}") from None
        except OSError as e:
            raise LlmError(reason=f"{url}: {e}") from None

    def post(self, path: str, body: dict[str, Any]) -> Any:
        """Sends JSON, and reads the JSON of the answer."""
        with self.ask(path, body) as answer:
            text = answer.read().decode("utf-8", "replace")
        try:
            return json.loads(text)
        except ValueError:
            reason = f"{self.base}{path} did not answer JSON"
            raise LlmError(reason=reason) from None


def connect(
    base: str, name: str, key: Secret | None = None, timeout: float = 300.0
) -> Model:
    """The model a server knows by a name."""
    return Model(base, name, key, timeout)


def refusal(url: str, status: int, text: str) -> LlmError:
    """What a server that refuses says."""
    said = text
    try:
        said = json.loads(text)["error"]["message"] or text
    except (ValueError, LookupError, TypeError):
        pass
    return LlmError(reason=f"{url} answered {status}: {said}")


def first_choice(answer: Any) -> Any:
    """The first answer of a reply of the server."""
    try:
        return answer["choices"][0]
    except (LookupError, TypeError):
        reason = "the server's answer has no `choices`"
        raise LlmError(reason=reason) from None


def settings(
    max_tokens: int,
    temperature: float,
    top_p: float,
    stop: list[str] | None,
    seed: int | None,
) -> dict[str, Any]:
    """What a request says of the answer wanted."""
    out: dict[str, Any] = {
        "max_tokens": max_tokens, "temperature": temperature, "top_p": top_p
    }
    if stop:
        out["stop"] = stop
    if seed is not None:
        out["seed"] = seed
    return out


def told(messages: list[Message]) -> list[dict[str, Any]]:
    """A conversation as the API reads it."""
    out: list[dict[str, Any]] = []
    calls = 0
    for m in messages:
        if m.role == Role.Call:
            calls += 1
            try:
                call = json.loads(m.text)
            except ValueError as e:
                reason = "a `Role.Call` message is not the JSON of a call"
                raise LlmError(reason=f"{reason}: {e}") from None
            function = {
                "name": call.get("name", ""),
                "arguments": to_text(call.get("arguments")),
            }
            one = {
                "id": f"call_{calls}", "type": "function",
                "function": function,
            }
            out.append({
                "role": "assistant", "content": None, "tool_calls": [one]
            })
        elif m.role == Role.Tool:
            out.append({
                "role": "tool", "tool_call_id": f"call_{calls}",
                "content": m.text,
            })
        else:
            out.append({"role": m.role.name.lower(), "content": m.text})
    return out


def doc_of(kind: Any) -> str:
    """The comment of a class, not what a dataclass says by itself."""
    doc = " ".join((kind.__doc__ or "").split())
    return "" if doc.startswith(kind.__name__ + "(") else doc


def schema_of(kind: Any) -> dict[str, Any]:
    """The JSON Schema of a kind, for a model to follow."""
    origin = typing.get_origin(kind)
    args = typing.get_args(kind)
    if origin in (types.UnionType, typing.Union):
        return schema_of(args[0])
    if origin is list:
        return {"type": "array", "items": schema_of(args[0])}
    if origin is dict:
        inner = schema_of(args[1])
        return {"type": "object", "additionalProperties": inner}
    if isinstance(kind, type) and issubclass(kind, Enum):
        names = [kebab_case(each.name) for each in kind]
        return {"type": "string", "enum": names}
    if is_dataclass(kind):
        return object_schema(kind)
    simple = {str: "string", bool: "boolean", int: "integer"}
    return {"type": simple.get(kind, "number")}


def object_schema(kind: Any) -> dict[str, Any]:
    """The same, of the fields of a dataclass."""
    hints = typing.get_type_hints(kind)
    properties = {}
    required = []
    for f in fields(kind):
        name = key_of(f)
        properties[name] = schema_of(hints[f.name])
        if f.metadata.get("help"):
            properties[name]["description"] = f.metadata["help"]
        if type(None) not in typing.get_args(hints[f.name]):
            required.append(name)
    return {"type": "object", "properties": properties, "required": required}


def json_schema(kind: Any) -> str:
    """The JSON Schema of a kind, as text."""
    return json.dumps(schema_of(kind), ensure_ascii=False)


def tool_name(tool: Any, kind: Any) -> str:
    """The name of a tool, get_weather for the case GetWeather."""
    name = tool.__name__.removeprefix(kind.__name__)
    return kebab_case(name).replace("-", "_")


def chat(
    model: Model,
    messages: list[Message],
    max_tokens: int = 256,
    temperature: float = 0.8,
    top_k: int = 40,
    top_p: float = 0.95,
    repeat_penalty: float | None = None,
    stop: list[str] | None = None,
    seed: int | None = None,
    kind: Any = str,
) -> Any:
    """The model's answer to a conversation: a text, or a kind."""
    body = {"model": model.name, "messages": told(messages)}
    body |= settings(max_tokens, temperature, top_p, stop, seed)
    if kind is not str:
        wanted = {"name": "answer", "schema": schema_of(kind)}
        body["response_format"] = {
            "type": "json_schema", "json_schema": wanted
        }
    answer = first_choice(model.post("/chat/completions", body))
    content = (answer.get("message") or {}).get("content") or ""
    if kind is str:
        return content
    try:
        return parse_json(content, kind)
    except JsonError as e:
        reason = f"the model's JSON does not read: {e.reason}"
        raise LlmError(reason=reason) from None


def chat_tools(
    model: Model,
    messages: list[Message],
    max_tokens: int = 256,
    temperature: float = 0.8,
    top_k: int = 40,
    top_p: float = 0.95,
    repeat_penalty: float | None = None,
    seed: int | None = None,
    kind: Any = None,
) -> Reply:
    """The same, where the model may call one of the cases of a kind."""
    body = {"model": model.name, "messages": told(messages)}
    body |= settings(max_tokens, temperature, top_p, None, seed)
    known = {tool_name(each, kind): each for each in kind.__subclasses__()}
    body["tools"] = []
    for name, tool in known.items():
        function = {"name": name}
        if doc_of(tool):
            function["description"] = doc_of(tool)
        function["parameters"] = object_schema(tool)
        body["tools"].append({"type": "function", "function": function})
    answer = first_choice(model.post("/chat/completions", body))
    message = answer.get("message") or {}
    if not message.get("tool_calls"):
        return ReplyText(message.get("content") or "")
    function = message["tool_calls"][0].get("function") or {}
    name = function.get("name", "")
    if name not in known:
        reason = f"the model called `{name}`, which is not one of its tools"
        raise LlmError(reason=reason)
    return ReplyCall(read_call(name, known[name], function))


def read_call(name: str, tool: Any, function: Any) -> Any:
    """The tool a model calls, with its arguments."""
    try:
        given = json.loads(function.get("arguments") or "{}")
    except ValueError as e:
        reason = f"the model's call does not read: {e}"
        raise LlmError(reason=reason) from None
    hints = typing.get_type_hints(tool)
    held = {}
    for f in fields(tool):
        key = key_of(f)
        if key in given:
            try:
                held[f.name] = from_value(given[key], hints[f.name])
            except JsonError as e:
                where = f"the argument `{key}` of `{name}`"
                reason = f"{where} does not read: {e.reason}"
                raise LlmError(reason=reason) from None
        elif f.default is MISSING:
            if type(None) not in typing.get_args(hints[f.name]):
                reason = f"the call of `{name}` has no `{key}`"
                raise LlmError(reason=reason)
            held[f.name] = None
    return tool(**held)


def called(reply: Reply) -> Message:
    """The message that writes a reply in the conversation."""
    if isinstance(reply, ReplyText):
        return Message(role=Role.Assistant, text=reply.text)
    tool = getattr(reply, "tool")
    args = {
        key_of(f): getattr(tool, f.name) for f in fields(tool)
    }
    name = tool_name(type(tool), type(tool).__mro__[1])
    inside = ", ".join(
        f"{to_text(key)}: {to_text(value)}" for key, value in args.items()
    )
    text = f'{{"name": {to_text(name)}, "arguments": {{{inside}}}}}'
    return Message(role=Role.Call, text=text)


def generate(
    model: Model,
    prompt: str,
    max_tokens: int = 256,
    temperature: float = 0.8,
    top_k: int = 40,
    top_p: float = 0.95,
    repeat_penalty: float | None = None,
    stop: list[str] | None = None,
    seed: int | None = None,
) -> str:
    """The text that follows a prompt."""
    body = {"model": model.name, "prompt": prompt}
    body |= settings(max_tokens, temperature, top_p, stop, seed)
    return first_choice(model.post("/completions", body)).get("text") or ""


def chat_stream(
    model: Model,
    messages: list[Message],
    to: TextIO,
    max_tokens: int = 256,
    temperature: float = 0.8,
    top_k: int = 40,
    top_p: float = 0.95,
    repeat_penalty: float = 1.1,
    stop: list[str] | None = None,
    seed: int | None = None,
) -> str:
    """The answer to a conversation, written as it comes."""
    body = {"model": model.name, "messages": told(messages)}
    body |= settings(max_tokens, temperature, top_p, stop, seed)
    return streamed(model, "/chat/completions", body, to)


def stream(
    model: Model,
    prompt: str,
    to: TextIO,
    max_tokens: int = 256,
    temperature: float = 0.8,
    top_k: int = 40,
    top_p: float = 0.95,
    repeat_penalty: float = 1.1,
    stop: list[str] | None = None,
    seed: int | None = None,
) -> str:
    """The text that follows a prompt, written as it comes."""
    body = {"model": model.name, "prompt": prompt}
    body |= settings(max_tokens, temperature, top_p, stop, seed)
    return streamed(model, "/completions", body, to)


def streamed(
    model: Model, path: str, body: dict[str, Any], to: TextIO
) -> str:
    """Asks for an answer in pieces, and writes each as it comes."""
    url = model.base + path
    text = ""
    with model.ask(path, body | {"stream": True}) as answer:
        for line in answer:
            if not line.startswith(b"data:"):
                continue
            data = line[5:].decode("utf-8", "replace").strip()
            if data == "[DONE]":
                return text
            try:
                event = json.loads(data)
            except ValueError:
                reason = f"{url} sent an event that is not JSON"
                raise LlmError(reason=reason) from None
            if event.get("error"):
                raise refusal(url, 200, data)
            for choice in event.get("choices") or []:
                delta = choice.get("delta") or {}
                piece = choice.get("text") or delta.get("content") or ""
                print(piece, end="", file=to, flush=True)
                text += piece
                if choice.get("finish_reason") is not None:
                    return text
    raise LlmError(reason=f"{url} stopped before the end of its answer")
