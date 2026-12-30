"""A database in one file, and the dataclasses it keeps."""

import re
import sqlite3
import types
import typing
from dataclasses import MISSING, dataclass, fields, is_dataclass
from enum import Enum
from typing import Any

from std.helpers import kebab_case

MARKS = re.compile(
    r"'(?:[^']|'')*'|\"(?:[^\"]|\"\")*\"|--[^\n]*|/\*.*?\*/|(\?|[:@$]\w+)",
    re.DOTALL,
)

NAMES = {
    int: "a whole number",
    float: "a float",
    str: "a text",
    bytes: "bytes",
    type(None): "NULL",
}


@dataclass
class SqliteError(Exception):
    """A statement SQLite refuses, or a value that does not fit."""

    code: int
    reason: str

    def __str__(self) -> str:
        return repr(self)


def refused(reason: str) -> SqliteError:
    """What this module refuses by itself."""
    return SqliteError(code=0, reason=reason)


def statements(sql: str) -> list[str]:
    """The statements of a text, without those that say nothing."""
    out = []
    held = ""
    for part in re.split("(?<=;)", sql):
        held += part
        if sqlite3.complete_statement(held):
            out.append(held)
            held = ""
    out.append(held)
    return [each for each in out if says_something(each)]


def says_something(sql: str) -> bool:
    """Whether a text holds more than comments."""
    left = re.sub(r"--[^\n]*|/\*.*?\*/", "", sql, flags=re.DOTALL)
    return left.strip(" \t\r\n;") != ""


def only(sql: str) -> str:
    """The one statement of a text."""
    found = statements(sql)
    if not found:
        raise refused("no statement")
    if len(found) > 1:
        reason = "several statements: only `run`, without values, takes them"
        raise refused(reason)
    return found[0]


def to_sql(value: Any) -> Any:
    """A value as SQLite takes it."""
    if isinstance(value, Enum):
        return kebab_case(value.name)
    if isinstance(value, float) and value != value:
        reason = "SQLite holds no NaN: use an `Optional`, and `None`"
        raise refused(reason)
    if isinstance(value, int) and not -(1 << 63) <= value < 1 << 63:
        reason = "is past the whole numbers of SQLite, those of an `i64`"
        raise refused(f"{value} {reason}")
    return value


def given(sql: str, values: Any) -> Any:
    """What fills the marks of a statement: a list, or a dataclass."""
    marks = [each[1] for each in MARKS.finditer(sql) if each[1]]
    if not is_dataclass(values):
        items = values or []
        if len(marks) != len(items):
            count = len(items)
            reason = f"this statement has {len(marks)} `?`, and the list"
            raise refused(f"{reason} {count}")
        for mark in marks:
            if mark != "?":
                reason = f"a list fills `?`, not `{mark}`"
                raise refused(f"{reason}, which takes a struct")
        return [to_sql(each) for each in items]
    if not marks:
        reason = "this statement has no `:name` to give the fields"
        raise refused(f"{reason} of a struct to")
    held = {f.name.removesuffix("_"): f.name for f in fields(values)}
    out = {}
    for mark in marks:
        if mark == "?":
            reason = "a struct fills `:name`, not `?`, which takes a list"
            raise refused(reason)
        if mark[1:] not in held:
            raise refused(f"no field for `{mark}`")
        out[mark[1:]] = to_sql(getattr(values, held[mark[1:]]))
    return out


def optional_of(kind: Any) -> Any:
    """What an optional kind holds, None for another kind."""
    if typing.get_origin(kind) in (types.UnionType, typing.Union):
        return typing.get_args(kind)[0]
    return None


def from_sql(value: Any, kind: Any) -> Any:
    """A value of SQLite as a kind."""
    held = optional_of(kind)
    if held is not None:
        return None if value is None else from_sql(value, held)
    found = NAMES[type(value)]
    if kind is bool:
        if type(value) is not int or value not in (0, 1):
            shown = value if type(value) is int else found
            raise refused(f"expected 0 or 1, found {shown}")
        return value == 1
    if kind is float and type(value) in (int, float):
        return float(value)
    if kind is bytearray and type(value) is bytes:
        return bytearray(value)
    if kind in (int, str) and type(value) is kind:
        return value
    if isinstance(kind, type) and issubclass(kind, Enum):
        if type(value) is not str:
            raise refused(f"expected a text, found {found}")
        names = {kebab_case(each.name): each for each in kind}
        if value not in names:
            raise refused(f"`{value}` is not one of {', '.join(names)}")
        return names[value]
    wanted = {
        int: "a whole number", float: "a number", bytearray: "bytes"
    }.get(kind, "a text")
    raise refused(f"expected {wanted}, found {found}")


def quoted(name: str) -> str:
    """A name between quotes, whatever it holds."""
    return '"' + name.replace('"', '""') + '"'


def column_type(kind: Any) -> str:
    """The type of a column that holds a kind."""
    kind = optional_of(kind) or kind
    known = {int: "INTEGER", bool: "INTEGER", float: "REAL"}
    known[bytearray] = "BLOB"
    return known.get(kind, "TEXT")


def column_of(names: list[str], name: str) -> int | None:
    """The place of a column, None if there is none."""
    if names.count(name) > 1:
        reason = f"two columns are named `{name}`: name one with `AS`"
        raise refused(reason)
    return names.index(name) if name in names else None


class Database:
    """An open database, closed when it goes."""

    def __init__(self, link: sqlite3.Connection) -> None:
        self.link = link

    def execute(self, sql: str, values: Any = ()) -> sqlite3.Cursor:
        """Runs a statement, and says what SQLite refuses."""
        try:
            return self.link.execute(sql, values)
        except sqlite3.Error as e:
            code = getattr(e, "sqlite_errorcode", 0) & 255
            raise SqliteError(code=code, reason=str(e)) from None

    def run(self, sql: str, values: Any = None) -> int:
        """Runs statements, and gives how many rows they changed."""
        before = self.link.total_changes
        if values:
            one = only(sql)
            self.execute(one, given(one, values)).fetchall()
            return self.link.total_changes - before
        found = statements(sql)
        if not found:
            raise refused("no statement")
        for one in found:
            self.execute(one, given(one, values)).fetchall()
        return self.link.total_changes - before

    def query(self, sql: str, values: Any = None, kind: Any = str) -> Any:
        """The rows a statement gives, each as a kind."""
        one = only(sql)
        filled = given(one, values)
        if re.match(r"\s*(INSERT|UPDATE|DELETE|CREATE|DROP)\b", one, re.I):
            if not re.search(r"\bRETURNING\b", one, re.I):
                raise refused("this statement gives no rows: `run` runs it")
        cursor = self.execute(one, filled)
        if cursor.description is None:
            raise refused("this statement gives no rows: `run` runs it")
        names = [each[0] for each in cursor.description]
        if is_dataclass(kind):
            return self.structs(cursor, names, kind)
        if len(names) != 1:
            raise refused(f"{len(names)} columns: a struct reads them")
        out = []
        for row in cursor:
            try:
                out.append(from_sql(row[0], kind))
            except SqliteError as e:
                raise refused(f"row {len(out) + 1}: {e.reason}") from None
        return out

    def structs(
        self, cursor: sqlite3.Cursor, names: list[str], kind: Any
    ) -> Any:
        """Rows as dataclasses, each field from the column of its name."""
        hints = typing.get_type_hints(kind)
        places = {}
        for f in fields(kind):
            name = f.name.removesuffix("_")
            place = column_of(names, name)
            if place is not None:
                places[f.name] = place
            elif f.default is MISSING and f.default_factory is MISSING:
                if optional_of(hints[f.name]) is None:
                    raise refused(f"no column for the field `{name}`")
                places[f.name] = None
        out: list[Any] = []
        for row in cursor:
            held = {}
            for name, place in places.items():
                try:
                    held[name] = None if place is None else (
                        from_sql(row[place], hints[name])
                    )
                except SqliteError as e:
                    where = f"row {len(out) + 1}, `{name}`"
                    raise refused(f"{where}: {e.reason}") from None
            out.append(kind(**held))
        return out

    def create(
        self,
        table: str,
        if_missing: bool = False,
        key: str = "",
        kind: Any = None,
    ) -> None:
        """Makes a table with a column for each field of a dataclass."""
        hints = typing.get_type_hints(kind)
        columns = []
        names = [f.name for f in fields(kind)]
        for name in names:
            column = quoted(name.removesuffix("_"))
            column += " " + column_type(hints[name])
            if optional_of(hints[name]) is None:
                column += " NOT NULL"
            if name.removesuffix("_") == key:
                column += " PRIMARY KEY"
            columns.append(column)
        if key and key not in [name.removesuffix("_") for name in names]:
            raise refused(f"no field `{key}` to be the key")
        missing = "IF NOT EXISTS " if if_missing else ""
        listed = ", ".join(columns)
        self.run(f"CREATE TABLE {missing}{quoted(table)} ({listed})")

    def insert(self, table: str, rows: Any) -> int:
        """Adds a dataclass or a list of them, all or none."""
        if not isinstance(rows, list):
            self.insert_one(table, rows)
            return 1
        if not rows:
            return 0
        self.run("SAVEPOINT rows_added")
        try:
            for each in rows:
                self.insert_one(table, each)
        except SqliteError:
            self.run("ROLLBACK TO rows_added")
            self.run("RELEASE rows_added")
            raise
        self.run("RELEASE rows_added")
        return len(rows)

    def insert_one(self, table: str, row: Any) -> None:
        names = [f.name for f in fields(row)]
        held = []
        for name in names:
            try:
                held.append(to_sql(getattr(row, name)))
            except SqliteError as e:
                reason = f"`{name}`: {e.reason}"
                raise SqliteError(e.code, reason) from None
        listed = ", ".join(quoted(each.removesuffix("_")) for each in names)
        marks = ", ".join("?" for _ in names)
        self.execute(
            f"INSERT INTO {quoted(table)} ({listed}) VALUES ({marks})", held
        )

    def transaction(self) -> Transaction:
        """Changes kept all together by commit, or not at all."""
        self.run("BEGIN IMMEDIATE")
        return Transaction(self)

    def __del__(self) -> None:
        self.link.close()


class Transaction:
    """Changes kept together, undone at the end without a commit."""

    def __init__(self, db: Database) -> None:
        self.db = db
        self.over = False

    def __enter__(self) -> Transaction:
        return self

    def commit(self) -> None:
        """Keeps what was changed."""
        if self.over:
            raise refused("this transaction is over")
        self.db.run("COMMIT")
        self.over = True

    def __exit__(self, *error: object) -> None:
        if not self.over:
            self.over = True
            self.db.run("ROLLBACK")


def open(path: str, read_only: bool = False, timeout: float = 5.0) -> Database:
    """Opens the database of a file, made empty if there is none."""
    if path == "" or "\0" in path:
        raise refused("a database needs a path")
    name = path
    if read_only:
        safe = re.sub(r"[%?#]", lambda c: f"%{ord(c[0]):02x}", path)
        name = f"file:{safe}?mode=ro"
    try:
        link = sqlite3.connect(
            name, timeout, isolation_level=None, uri=read_only
        )
    except sqlite3.Error as e:
        code = getattr(e, "sqlite_errorcode", 0) & 255
        reason = f"{path}: {e}"
        raise SqliteError(code=code, reason=reason) from None
    db = Database(link)
    db.run("PRAGMA foreign_keys = ON")
    return db
