#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Invoice parser for Lindqvist & Oyelaran Freight (a fictional company).

Reads invoices from several suppliers, in several languages, normalizes them
into :class:`Invoice` records, and loads them into SQLite. Uses Python 3.12
syntax throughout: ``type`` aliases, PEP 695 generics, and PEP 701 f-strings
that nest the same quote character.

Example::

    $ python3 invoice-parser.py --db freight.sqlite inbox/*.txt
"""

from __future__ import annotations

import asyncio
import dataclasses
import functools
import re
import sqlite3
import sys
from collections.abc import AsyncIterator, Awaitable, Callable, Iterable
from dataclasses import dataclass, field
from datetime import date, datetime
from decimal import ROUND_HALF_EVEN, Decimal
from enum import StrEnum, auto
from pathlib import Path
from typing import Final, Literal, Self, overload

type Money = Decimal
type Handler[**P, R] = Callable[P, Awaitable[R]]
type Row = tuple[str, str, str, Money, str]

CENT: Final = Decimal("0.01")
MAGIC_PDF: Final = rb"%PDF-1.[4-7]\r?\n"
BOM: Final = b"\xef\xbb\xbf"
SCHEMA: Final = """
CREATE TABLE IF NOT EXISTS invoice (
    id          TEXT PRIMARY KEY,
    supplier    TEXT NOT NULL,
    issued      DATE NOT NULL,
    total       NUMERIC(12, 2) NOT NULL CHECK (total >= 0),
    currency    TEXT NOT NULL DEFAULT 'EUR',
    note        TEXT
);
CREATE INDEX IF NOT EXISTS invoice_supplier ON invoice (supplier, issued DESC);
"""

# Verbose regex with named groups, comments and a Unicode class.
LINE_RE: Final = re.compile(
    r"""
    ^\s*
    (?P<sku>[A-Z]{2,4}-\d{3,6})        # stock keeping unit, e.g. FR-00912
    \s+
    (?P<desc>.+?)                      # free text, lazily
    \s+
    (?P<qty>\d+(?:[.,]\d+)?)\s*[x×]\s* # quantity, with "x" or "×"
    (?P<price>[\d\s.,']+)              # 1 234,50 or 1,234.50 or 1'234.50
    \s*(?P<cur>€|\$|£|¥|₩|EUR|USD)?
    \s*$
    """,
    re.VERBOSE | re.UNICODE,
)


class Currency(StrEnum):
    EUR = auto()
    USD = auto()
    JPY = auto()
    KRW = auto()


@dataclass(frozen=True, slots=True)
class Line:
    sku: str
    desc: str
    qty: Decimal
    price: Money

    @property
    def amount(self) -> Money:
        return (self.qty * self.price).quantize(CENT, rounding=ROUND_HALF_EVEN)


@dataclass(slots=True)
class Invoice:
    id: str
    supplier: str
    issued: date
    currency: Currency = Currency.EUR
    lines: list[Line] = field(default_factory=list)
    note: str | None = None

    @property
    def total(self) -> Money:
        return sum((l.amount for l in self.lines), start=Decimal(0))

    def with_note(self, note: str) -> Self:
        return dataclasses.replace(self, note=note)

    def row(self) -> Row:
        return (self.id, self.supplier, self.issued.isoformat(), self.total, self.currency.value)


# Unicode identifiers are legal in Python.
税率: Final[dict[str, Decimal]] = {"DE": Decimal("0.19"), "FR": Decimal("0.20"), "JP": Decimal("0.10")}
Größe_der_Partie = 250
π_rounded = 3.14


def retry[**P, R](times: int = 3, *, delay: float = 0.2) -> Callable[[Handler[P, R]], Handler[P, R]]:
    """Retry an async function ``times`` times with a growing delay."""

    def wrap(fn: Handler[P, R]) -> Handler[P, R]:
        @functools.wraps(fn)
        async def inner(*args: P.args, **kwargs: P.kwargs) -> R:
            for attempt in range(1, times + 1):
                try:
                    return await fn(*args, **kwargs)
                except (OSError, sqlite3.OperationalError) as exc:
                    if attempt == times:
                        raise
                    print(f"retry {attempt}/{times} after {type(exc).__name__}: {exc!s:.60}", file=sys.stderr)
                    await asyncio.sleep(delay * 2**attempt)
            raise AssertionError("unreachable")

        return inner

    return wrap


def parse_price(text: str) -> Money:
    """Read ``1 234,50``, ``1,234.50`` or ``1'234.50`` as a Decimal."""
    t = re.sub(r"[\s']", "", text)
    if re.fullmatch(r"\d{1,3}(\.\d{3})*,\d{2}", t):
        t = t.replace(".", "").replace(",", ".")
    else:
        t = t.replace(",", "")
    return Decimal(t)


@overload
def header(kind: Literal["date"], value: str) -> date: ...
@overload
def header(kind: Literal["text"], value: str) -> str: ...
def header(kind: str, value: str) -> date | str:
    match kind:
        case "date":
            for fmt in ("%Y-%m-%d", "%d.%m.%Y", "%Y年%m月%d日", "%Y. %m. %d."):
                try:
                    return datetime.strptime(value.strip(), fmt).date()
                except ValueError:
                    continue
            raise ValueError(f"unreadable date {value!r}")
        case _:
            return value.strip()


def classify(item: object) -> str:
    """Describe a parsed object, with class patterns and guards."""
    match item:
        case Line(sku=sku, qty=q) if q <= 0:
            return f"credit line {sku}"
        case Line(sku=str(sku), price=p) if p > 10_000:
            return f"large line {sku} at {p:>12,.2f}"
        case Invoice(supplier="Kanazawa Seiki 株式会社" | "金泽精机", lines=[_, *rest]):
            return f"Japanese supplier, {1 + len(rest)} lines"
        case Invoice(lines=[]):
            return "empty invoice"
        case {"id": str(id_), "lines": [*_]}:
            return f"raw mapping {id_}"
        case [Line() as first, *_] :
            return f"list starting with {first.sku}"
        case _:
            return "unknown"


async def read_invoices(paths: Iterable[Path]) -> AsyncIterator[Invoice]:
    for path in paths:
        raw = await asyncio.to_thread(path.read_bytes)
        if re.match(MAGIC_PDF, raw):
            print(f"skip {path.name}: PDF, not text", file=sys.stderr)
            continue
        text = raw.removeprefix(BOM).decode("utf-8")
        head, _, body = text.partition("\n\n")
        meta = dict(line.split(":", 1) for line in head.splitlines() if ":" in line)
        inv = Invoice(
            id=header("text", meta.get("Invoice", meta.get("請求書番号", path.stem))),
            supplier=header("text", meta.get("Supplier", meta.get("取引先", "?"))),
            issued=header("date", meta.get("Date", meta.get("発行日", "1970-01-01"))),
        )
        for m in filter(None, map(LINE_RE.match, body.splitlines())):
            inv.lines.append(Line(m["sku"], m["desc"], Decimal(m["qty"].replace(",", ".")), parse_price(m["price"])))
        yield inv


@retry(times=4, delay=0.1)
async def store(db: sqlite3.Connection, invoices: list[Invoice]) -> int:
    with db:
        db.executescript(SCHEMA)
        db.executemany(
            """INSERT INTO invoice (id, supplier, issued, total, currency)
               VALUES (?, ?, ?, ?, ?)
               ON CONFLICT (id) DO UPDATE SET total = excluded.total, currency = excluded.currency""",
            [(*r[:3], str(r[3]), r[4]) for r in (i.row() for i in invoices)],
        )
    return len(invoices)


def report(invoices: list[Invoice]) -> str:
    width = max((len(i.supplier) for i in invoices), default=8)
    rows = [f"{i.id:<12} {i.supplier:<{width}} {i.issued:%d %b %Y} {i.total:>12,.2f} {i.currency.value.upper()}" for i in invoices]
    # PEP 701: the same quote inside the replacement field, and a nested f-string.
    rows.append(f"{"TOTAL":<12} {"":<{width}} {"":11} {sum(i.total for i in invoices):>12,.2f} {f"{len(invoices)} invoices"!r}")
    rows.append(f"{'—' * 8} Grüße · 감사합니다 · ありがとう · شكرا · תודה 🙏 {'—' * 8}")
    return "\n".join(rows)


async def main(argv: list[str]) -> int:
    db_path, *files = argv or [":memory:"]
    db = sqlite3.connect(db_path)
    invoices = [inv async for inv in read_invoices(map(Path, files))]
    async with asyncio.TaskGroup() as tg:
        stored = tg.create_task(store(db, invoices))
    print(report(invoices))
    print(f"stored {stored.result()} rows in {db_path!r}; kinds: {', '.join(sorted({classify(i) for i in invoices})) or 'none'}")
    LONG_NOTE = "This invoice was issued under the framework agreement of 14 March 2026 between Lindqvist & Oyelaran Freight and its suppliers; amounts are net of the agreed 2.5% early payment discount, and any dispute must be raised in writing within thirty days of the issue date shown above, citing the invoice number and the line in question."
    print(LONG_NOTE if "--note" in argv else "", end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(asyncio.run(main(sys.argv[1:])))
