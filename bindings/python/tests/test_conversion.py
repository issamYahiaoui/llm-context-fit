"""Messages cross into Rust as Python objects; the result must match a JSON round trip."""

import json
import math
from typing import Any

import pytest

from llm_context_fit import InvalidInputError, fit

NUMBERS: list[Any] = [
    *(0, -1, 2**63 - 1, 2**64 - 1, 2**70, -(2**70)),
    *(0.1, 1.0, -0.0, 1e21, 1e-7, 2.5e300),
]


def message(extra: dict[str, Any]) -> dict[str, Any]:
    return {"role": "user", "content": "hi", **extra}


def test_output_equals_a_json_round_trip() -> None:
    meta: dict[str, Any] = {
        "numbers": NUMBERS,
        "flags": [True, False, None],
        "text": 'é 日本 \U0001f600 "quoted" \\ \n',
        "nested": {"b": [{"c": []}, {}], "a": 1},
        "pair": (1, "two"),
    }
    messages = [message({"metadata": meta})]
    out = fit(messages, 10**9, counter="chars").messages
    expected = json.loads(json.dumps(messages))
    assert json.dumps(out) == json.dumps(expected)
    numbers = out[0]["metadata"]["numbers"]
    assert [type(n) for n in numbers] == [type(n) for n in NUMBERS]


def test_field_order_is_kept() -> None:
    messages = [{"content": "hi", "zeta": 1, "role": "user", "alpha": 2}]
    out = fit(messages, 10**9, counter="chars").messages
    assert list(out[0]) == ["role", "content", "zeta", "alpha"]


def test_keys_are_written_like_json_dumps() -> None:
    keys = {"s": 0, 7: 1, 2.5: 2, True: 3, None: 4}
    out = fit([message({"keys": keys})], 10**9, counter="chars").messages
    assert out[0]["keys"] == json.loads(json.dumps(keys))


def test_counts_match_a_json_round_trip() -> None:
    meta = {"values": NUMBERS, "pair": (1, 2)}
    content = [{"type": "text", "text": "hello", "meta": meta}]
    native = fit([{"role": "user", "content": content}], 10**9, counter="o200k")
    decoded = json.loads(json.dumps([{"role": "user", "content": content}]))
    via_json = fit(decoded, 10**9, counter="o200k")
    assert native.report.tokens_before == via_json.report.tokens_before


@pytest.mark.parametrize(
    ("value", "words"),
    [
        ({1, 2}, "set"),
        (b"bytes", "bytes"),
        (object(), "object"),
        (math.nan, "nan"),
        (math.inf, "inf"),
    ],
)
def test_values_json_cannot_hold_are_invalid_input(value: object, words: str) -> None:
    with pytest.raises(InvalidInputError, match=words):
        fit([message({"meta": value})], 10**9, counter="chars")


def test_unsupported_key_is_invalid_input() -> None:
    with pytest.raises(InvalidInputError, match="tuple as a key"):
        fit([message({"meta": {(1, 2): "x"}})], 10**9, counter="chars")


def test_circular_value_is_invalid_input() -> None:
    loop: list[Any] = []
    loop.append(loop)
    with pytest.raises(InvalidInputError, match="circular"):
        fit([message({"meta": loop})], 10**9, counter="chars")


def test_input_is_not_changed() -> None:
    messages = [message({"pinned": True, "meta": {"a": [1, 2]}})]
    snapshot = json.dumps(messages)
    fit(messages, 10**9, counter="chars")
    assert json.dumps(messages) == snapshot
