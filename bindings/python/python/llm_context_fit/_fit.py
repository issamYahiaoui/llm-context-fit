"""The public `fit` function: Pydantic at the edge, Rust underneath."""

import json
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from typing import Any

from llm_context_fit import _native
from llm_context_fit._models import Counter, Policy, Report

Message = dict[str, Any]
SummarizeFn = Callable[[list[Message], int], str]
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
    callback: Callable[[str, int], str] | None = None
    if summarize is not None:
        user_fn = summarize

        def call_user(messages_json: str, max_tokens: int) -> str:
            return user_fn(json.loads(messages_json), max_tokens)

        callback = call_user

    name, count = ("o200k", counter) if callable(counter) else (counter, None)
    out_messages, report = _native.fit_json(
        json.dumps(list(messages)), budget, policy_json, name, callback, count
    )
    return FitResult(messages=json.loads(out_messages), report=Report.model_validate_json(report))


def count_tokens(text: str, counter: Counter = "o200k") -> int:
    """Count tokens in `text` the same way `fit` does."""
    return _native.count_tokens(text, counter)
