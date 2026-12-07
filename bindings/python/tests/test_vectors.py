"""The shared vectors in tests/vectors, through the Python binding."""

from typing import Any

import pytest

from conftest import load_vectors
from llm_context_fit import Counter, CountTokens, Policy, TailorError, fit

ERRORS = {"budget_unreachable": "BudgetUnreachableError"}


def counter_for(name: str) -> Counter | CountTokens:
    """`len` is the caller-supplied counter: one token per character."""
    return len if name == "len" else name  # type: ignore[return-value]


@pytest.mark.parametrize("vector", load_vectors(), ids=lambda v: v["name"])
def test_vector(vector: dict[str, Any]) -> None:
    summary: str | None = vector["summary"]

    def summarize(_messages: list[dict[str, Any]], _max_tokens: int) -> str:
        assert summary is not None
        return summary

    expected = vector["expected"]
    run = lambda: fit(  # noqa: E731
        vector["input"],
        vector["budget"],
        Policy.model_validate(vector["policy"]),
        counter=counter_for(vector["counter"]),
        summarize=summarize if summary is not None else None,
    )
    if "error" in expected:
        with pytest.raises(TailorError) as info:
            run()
        assert type(info.value).__name__ == ERRORS[expected["error"]]
        return
    result = run()
    assert result.messages == expected["messages"]
    assert result.report.model_dump(mode="json", exclude_none=True) == expected["report"]
