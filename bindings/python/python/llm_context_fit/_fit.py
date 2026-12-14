"""The public `fit` function: Pydantic at the edge, Rust underneath."""

import copy
from collections.abc import Awaitable, Callable, Mapping, Sequence
from dataclasses import dataclass
from typing import Any, cast

from llm_context_fit import _native
from llm_context_fit._models import Counter, Policy, Report
from llm_context_fit._native import SummarizerError

Message = dict[str, Any]
SummarizeFn = Callable[[list[Message], int], str]
SummarizeAsyncFn = Callable[[list[Message], int], Awaitable[str]]
"""An `async def` summariser, for one that calls a model: messages and a token limit in."""
CountTokens = Callable[[str], int]
"""A token counter of your own: text in, a non-negative token count out."""


@dataclass(frozen=True, slots=True)
class FitResult:
    """The fitted messages and the report of what changed."""

    messages: list[Message]
    report: Report


def fit(
    messages: Sequence[Mapping[str, Any]],
    budget: int,
    policy: Policy | None = None,
    *,
    counter: Counter | CountTokens = "o200k",
    summarize: SummarizeFn | None = None,
) -> FitResult:
    """Fit OpenAI-style chat `messages` into `budget` tokens.

    `counter` is a built-in name or your own `(text) -> int` callable, for example the
    tokenizer of an Anthropic or Gemini model; the report then names it `custom`. If it
    raises or returns anything but a non-negative integer, `fit` raises `CounterError`.

    `summarize(messages, max_tokens) -> str` is called at most once, when the policy
    reaches its summarise step. Raises a `TailorError` subclass when the budget cannot
    be met or the input is invalid.
    """
    if budget < 0:
        raise ValueError("budget must not be negative")
    policy_json = (policy or Policy()).model_dump_json()
    name, count = ("o200k", counter) if callable(counter) else (counter, None)
    out_messages, report = _native.fit(list(messages), budget, policy_json, name, summarize, count)
    return FitResult(messages=out_messages, report=Report.model_validate_json(report))


class _SummaryRequested(Exception):
    """Stops the first pass of `fit_async` where the policy asks for a summary."""


async def fit_async(
    messages: Sequence[Mapping[str, Any]],
    budget: int,
    policy: Policy | None = None,
    *,
    counter: Counter | CountTokens = "o200k",
    summarize: SummarizeAsyncFn | None = None,
) -> FitResult:
    """`fit` with an `async def` summariser, awaited without blocking the event loop.

    The fit runs once up to the summarise step and records what to summarise; the
    summariser is awaited; then the fit runs again with its text. Without a summariser, or
    when the policy never reaches that step, it is one plain `fit`. Each pass is the same
    synchronous call as `fit`, a few milliseconds at 1k messages. A summariser that raises,
    or returns anything but a string, raises `SummarizerError` with it as the cause.
    """
    if summarize is None:
        return fit(messages, budget, policy, counter=counter)
    requested: list[tuple[list[Message], int]] = []

    def record(inputs: list[Message], max_tokens: int) -> str:
        requested.append((copy.deepcopy(inputs), max_tokens))
        raise _SummaryRequested

    try:
        return fit(messages, budget, policy, counter=counter, summarize=record)
    except SummarizerError as err:
        if not requested or not isinstance(err.__cause__, _SummaryRequested):
            raise
    inputs, max_tokens = requested[0]
    text = await _summarize_once(summarize, copy.deepcopy(inputs), max_tokens)

    def replay(again: list[Message], again_max: int) -> str:
        if again != inputs or again_max != max_tokens:
            message = "the second pass asked for a different summary; is the counter deterministic?"
            raise RuntimeError(message)
        return text

    return fit(messages, budget, policy, counter=counter, summarize=replay)


async def _summarize_once(
    summarize: SummarizeAsyncFn, inputs: list[Message], max_tokens: int
) -> str:
    try:
        text = cast(object, await summarize(inputs, max_tokens))  # callers may be untyped
    except Exception as err:
        raise SummarizerError(f"summariser failed: {err}") from err
    if not isinstance(text, str):
        cause = TypeError(f"summariser must return a string, got {type(text).__name__}")
        raise SummarizerError(f"summariser failed: {cause}") from cause
    return text


def count_tokens(text: str, counter: Counter = "o200k") -> int:
    """Count tokens in `text` the same way `fit` does."""
    return _native.count_tokens(text, counter)
