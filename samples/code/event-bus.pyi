# Type stub for ``tidewater.events``, the event bus of the fictional Tidewater
# scheduling service. Stubs carry signatures only: every body is ``...``.

import sys
from collections.abc import AsyncIterator, Awaitable, Callable, Coroutine, Iterator, Mapping, Sequence
from contextlib import AbstractAsyncContextManager
from datetime import datetime, timedelta
from enum import Enum, IntFlag
from types import TracebackType
from typing import (
    Any,
    ClassVar,
    Concatenate,
    Final,
    Generic,
    Literal,
    NamedTuple,
    NewType,
    ParamSpec,
    Protocol,
    SupportsIndex,
    TypeAlias,
    TypedDict,
    TypeVar,
    TypeVarTuple,
    Unpack,
    final,
    overload,
    runtime_checkable,
)

if sys.version_info >= (3, 11):
    from typing import Self, Never
else:
    from typing_extensions import Self, Never

if sys.version_info >= (3, 13):
    from warnings import deprecated
else:
    from typing_extensions import deprecated

__all__ = ["Bus", "Event", "Priority", "Subscriber", "subscribe", "emit", "EventId"]
__version__: Final[str]

T = TypeVar("T")
T_co = TypeVar("T_co", covariant=True)
T_contra = TypeVar("T_contra", contravariant=True)
E = TypeVar("E", bound="Event[Any]")
K = TypeVar("K", str, bytes)
N = TypeVar("N", int, float, default=int)
P = ParamSpec("P")
R = TypeVar("R")
Ts = TypeVarTuple("Ts")

EventId = NewType("EventId", str)
JSON: TypeAlias = dict[str, "JSON"] | list["JSON"] | str | int | float | bool | None
Handler: TypeAlias = Callable[[E], Awaitable[None]]
Topic: TypeAlias = Literal["booking.created", "booking.cancelled", "room.闭馆", "予約.変更", "예약.확정"]

class Priority(IntFlag):
    LOW = 1
    NORMAL = 2
    HIGH = 4
    URGENT = 8
    ANY = LOW | NORMAL | HIGH | URGENT

class Delivery(Enum):
    AT_MOST_ONCE = "at-most-once"
    AT_LEAST_ONCE = "at-least-once"
    EXACTLY_ONCE = "exactly-once"

class Headers(TypedDict, total=False):
    trace_id: str
    tenant: str
    locale: Literal["en-US", "zh-CN", "zh-TW", "ja-JP", "ko-KR", "fr-FR", "de-DE", "es-ES", "ar-EG", "he-IL"]
    retries: int

class Stamp(NamedTuple):
    at: datetime
    by: str = "system"

@runtime_checkable
class SupportsTopic(Protocol):
    @property
    def topic(self) -> Topic: ...

class Subscriber(Protocol[T_contra]):
    """Anything with an async ``__call__`` taking one event."""
    def __call__(self, event: T_contra, /) -> Awaitable[None]: ...

class Serializer(Protocol[T]):
    def dumps(self, value: T, /, *, indent: int | None = ...) -> bytes: ...
    def loads(self, data: bytes | bytearray | memoryview, /) -> T: ...

class Event(Generic[T_co]):
    id: EventId
    topic: Topic
    payload: T_co
    headers: Headers
    stamp: Stamp
    priority: Priority
    registry: ClassVar[dict[str, type[Event[Any]]]]
    def __init__(self, topic: Topic, payload: T_co, *, headers: Headers | None = None, priority: Priority = ...) -> None: ...
    def __init_subclass__(cls, *, topic: Topic, **kwargs: Any) -> None: ...
    def with_headers(self, **headers: Unpack[Headers]) -> Self: ...
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class Envelope(Generic[*Ts]):
    """A tuple of events sent together; the shape is kept in the type."""
    def __init__(self, *events: *Ts) -> None: ...
    def __iter__(self) -> Iterator[Event[Any]]: ...
    def first(self: Envelope[T, *tuple[Any, ...]]) -> T: ...

class Subscription(AbstractAsyncContextManager["Subscription"]):
    topic: Topic
    active: bool
    async def __aenter__(self) -> Self: ...
    async def __aexit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
        /,
    ) -> bool | None: ...
    def __aiter__(self) -> AsyncIterator[Event[Any]]: ...
    def cancel(self) -> None: ...

class Bus:
    delivery: Delivery
    def __init__(
        self,
        url: str = "memory://",
        *,
        delivery: Delivery = ...,
        serializer: Serializer[JSON] | None = None,
        max_in_flight: SupportsIndex = 1024,
        ack_timeout: timedelta = ...,
    ) -> None: ...
    @overload
    def subscribe(self, topic: Topic, handler: Subscriber[Event[Any]], /) -> Subscription: ...
    @overload
    def subscribe(self, topic: Topic, /) -> Callable[[Subscriber[Event[Any]]], Subscription]: ...
    @overload
    def subscribe(self, topic: type[E], handler: Subscriber[E], /, *, priority: Priority = ...) -> Subscription: ...
    @overload
    async def emit(self, event: Event[T], /) -> EventId: ...
    @overload
    async def emit(self, topic: Topic, payload: JSON, /, **headers: Unpack[Headers]) -> EventId: ...
    @overload
    async def emit(self, events: Sequence[Event[Any]], /) -> list[EventId]: ...
    def history(self, topic: Topic | None = None, *, since: datetime | None = None, limit: int = 100) -> list[Event[Any]]: ...
    async def drain(self, timeout: float | None = None) -> None: ...
    @deprecated("Use Bus.subscribe(topic) as a decorator instead; on_topic goes away in 3.0.")
    def on_topic(self, topic: Topic) -> Callable[[Subscriber[Event[Any]]], Subscription]: ...
    def close(self) -> None: ...
    def __enter__(self) -> Self: ...
    def __exit__(self, *exc_info: object) -> None: ...

class Middleware(Protocol[P, R]):
    def __call__(self, call_next: Callable[P, Coroutine[Any, Any, R]], /, *args: P.args, **kwargs: P.kwargs) -> Coroutine[Any, Any, R]: ...

def with_bus(fn: Callable[Concatenate[Bus, P], Awaitable[R]]) -> Callable[P, Awaitable[R]]: ...
def with_retry(times: int = 3, *, backoff: float = 0.5) -> Callable[[Callable[P, Awaitable[R]]], Callable[P, Awaitable[R]]]: ...
def subscribe(topic: Topic, *, bus: Bus | None = None, priority: Priority = ...) -> Callable[[Callable[[E], Awaitable[None]]], Callable[[E], Awaitable[None]]]: ...
@overload
def emit(event: Event[Any], /) -> Awaitable[EventId]: ...
@overload
def emit(topic: Topic, payload: JSON, /, *, bus: Bus | None = None) -> Awaitable[EventId]: ...
def total(values: Sequence[N], /) -> N: ...
def first_key(m: Mapping[K, Any], /) -> K: ...
def fail(message: str, /) -> Never: ...
def bulk_load(rows: Sequence[tuple[EventId, Topic, bytes, datetime, Priority, Headers, Stamp | None, str | None, int, float, bool]], /, *, chunk_size: int = 500, on_conflict: Literal["skip", "replace", "fail"] = "skip", progress: Callable[[int, int], None] | None = None) -> int: ...

DEFAULT_BUS: Bus
MAX_PAYLOAD_BYTES: Final = 262_144
GREETING: Final = "欢迎 · ようこそ · 환영합니다 · أهلا · שלום 👋"
