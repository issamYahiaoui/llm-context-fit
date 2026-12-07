"""The pure-Python benchmark baseline produces the same output as the Rust core."""

from collections.abc import Callable
from typing import Any

import pytest

import reference
from conftest import load_vectors

# The baseline mirrors the OpenAI format the benchmark runs on; the Anthropic vectors are
# checked against the Rust core and both bindings in test_vectors.py.
CHAR_VECTORS = [
    v for v in load_vectors() if v["counter"] == "chars" and not v["name"].startswith("anthropic_")
]


@pytest.mark.parametrize("vector", CHAR_VECTORS, ids=lambda v: v["name"])
def test_reference_matches_vector(vector: dict[str, Any]) -> None:
    policy = reference.Policy(**vector["policy"])
    summary = vector["summary"]
    summarize: Callable[[list[dict[str, Any]], int], str] | None = None
    if summary is not None:
        text: str = summary

        def fixed(_m: list[dict[str, Any]], _n: int) -> str:
            return text

        summarize = fixed

    expected = vector["expected"]
    if "error" in expected:
        with pytest.raises(reference.Unreachable):
            reference.fit(vector["input"], vector["budget"], policy, reference.chars, summarize)
        return
    messages, report = reference.fit(
        vector["input"], vector["budget"], policy, reference.chars, summarize
    )
    assert messages == expected["messages"]
    assert {**report, "counter": "chars"} == expected["report"]
