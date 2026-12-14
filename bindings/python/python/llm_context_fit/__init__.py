"""Fit a conversation into a token budget without breaking it.

>>> from llm_context_fit import fit
>>> result = fit(messages, budget=4000)
>>> result.messages, result.report.changes
"""

from llm_context_fit._fit import CountTokens, FitResult, count_tokens, fit, fit_async
from llm_context_fit._models import (
    Change,
    Counter,
    Dropped,
    Policy,
    Report,
    Strategy,
    Summarized,
    TextMode,
    Truncated,
)
from llm_context_fit._native import (
    BudgetUnreachableError,
    CounterError,
    InvalidInputError,
    InvalidPolicyError,
    SummarizerError,
    TailorError,
    UnknownCounterError,
)

__all__ = [
    "BudgetUnreachableError",
    "Change",
    "CountTokens",
    "Counter",
    "CounterError",
    "Dropped",
    "FitResult",
    "InvalidInputError",
    "InvalidPolicyError",
    "Policy",
    "Report",
    "Strategy",
    "Summarized",
    "SummarizerError",
    "TailorError",
    "TextMode",
    "Truncated",
    "UnknownCounterError",
    "count_tokens",
    "fit",
    "fit_async",
]
