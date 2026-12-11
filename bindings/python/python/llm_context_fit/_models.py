"""Pydantic models for the policy going in and the report coming out."""

from enum import StrEnum
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, NonNegativeInt, PositiveInt

Counter = Literal["o200k", "cl100k", "chars"]


class Strategy(StrEnum):
    """One way of reducing a conversation, applied in the order the policy lists them."""

    TRUNCATE_TOOL_RESULTS = "truncate_tool_results"
    TRUNCATE_TOOL_RESULTS_EVENLY = "truncate_tool_results_evenly"
    SUMMARIZE = "summarize"
    DROP_OLDEST = "drop_oldest"


class TextMode(StrEnum):
    """Which part of a plain-text tool result survives a cut."""

    HEAD = "head"
    """Keep the start; the note goes at the end."""
    HEAD_TAIL = "head_tail"
    """Keep the start and the end; the note goes in the middle. For logs."""


class Policy(BaseModel):
    """How `fit` may change a conversation. Every field has a default."""

    model_config = ConfigDict(extra="forbid", frozen=True)

    pin_system: bool = True
    """Pin every `system` and `developer` message."""
    pin_last_user: bool = True
    """Pin the last `user` message."""
    pin: tuple[NonNegativeInt, ...] = ()
    """Extra message indices to pin."""
    keep_first_n: NonNegativeInt = 0
    """Pin the first N messages, not counting `system` and `developer` ones."""
    keep_last_n: NonNegativeInt = 0
    """Pin the last N messages, not counting `system` and `developer` ones."""
    tool_result_max_tokens: PositiveInt | None = None
    """Cut every unpinned tool result to at most this many tokens, even under budget."""
    min_tool_result_tokens: NonNegativeInt = 32
    """Never cut a tool result below this many tokens; drop it instead."""
    text_mode: TextMode = TextMode.HEAD
    """Which part of a plain-text tool result a cut keeps."""
    summary_max_tokens: PositiveInt = 256
    """Token limit for the summary."""
    summary_role: str = "system"
    """Role of the summary message."""
    strategies: tuple[Strategy, ...] = (
        Strategy.TRUNCATE_TOOL_RESULTS,
        Strategy.SUMMARIZE,
        Strategy.DROP_OLDEST,
    )
    """Strategies, in order."""


class _Change(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)
    reason: str


class Truncated(_Change):
    """A message's content was cut. Token counts are for the whole message."""

    action: Literal["truncated"] = "truncated"
    index: int
    block: int | None = None
    """Position of the Anthropic `tool_result` block in the message's content, when one was cut."""
    part: int | None = None
    """Position of the text part inside that block, when its content is a list."""
    role: str
    kind: Literal["json_array", "json_object", "json_compacted", "text"]
    kept: int
    total: int
    unit: Literal["items", "fields", "chars"]
    tokens_before: int
    tokens_after: int


class Summarized(_Change):
    """A run of messages was replaced by one summary."""

    action: Literal["summarized"] = "summarized"
    indices: tuple[int, ...]
    tokens_before: int
    tokens_after: int


class Dropped(_Change):
    """A message was removed."""

    action: Literal["dropped"] = "dropped"
    index: int
    role: str
    tokens: int


Change = Annotated[Truncated | Summarized | Dropped, Field(discriminator="action")]


class Report(BaseModel):
    """Every change `fit` made, and why. Indices refer to the input messages."""

    model_config = ConfigDict(extra="forbid", frozen=True)

    budget: int
    counter: str
    tokens_before: int
    tokens_after: int
    messages_before: int
    messages_after: int
    changes: tuple[Change, ...]
