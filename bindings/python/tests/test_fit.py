import json
from typing import Any

import pytest
from pydantic import ValidationError

from llm_context_fit import (
    BudgetUnreachableError,
    CounterError,
    Dropped,
    InvalidInputError,
    InvalidPolicyError,
    Policy,
    Strategy,
    Summarized,
    SummarizerError,
    TextMode,
    Truncated,
    UnknownCounterError,
    count_tokens,
    fit,
)

Conversation = list[dict[str, Any]]


def test_fits_unchanged(conversation: Conversation) -> None:
    result = fit(conversation, 100_000, counter="chars")
    assert result.messages == conversation
    assert result.report.changes == ()


def test_cuts_json_tool_result_by_whole_items(conversation: Conversation) -> None:
    before = fit(conversation, 100_000, counter="chars").report.tokens_before
    result = fit(conversation, before - 400, counter="chars")
    rows = json.loads(result.messages[3]["content"])
    assert rows[-1].endswith("of 60 items omitted]")
    (change,) = result.report.changes
    assert isinstance(change, Truncated)
    assert (change.kind, change.total, change.unit) == ("json_array", 60, "items")


def test_cuts_inside_an_anthropic_tool_result_block() -> None:
    rows = json.dumps([{"id": i, "title": f"Result number {i}"} for i in range(60)])
    messages: Conversation = [
        {"role": "user", "content": "Search."},
        {
            "role": "assistant",
            "content": [{"type": "tool_use", "id": "toolu_1", "name": "search", "input": {}}],
        },
        {
            "role": "user",
            "content": [{"type": "tool_result", "tool_use_id": "toolu_1", "content": rows}],
        },
        {"role": "user", "content": "Summarise the top three."},
    ]
    before = fit(messages, 100_000, counter="chars").report.tokens_before
    result = fit(messages, before - 300, counter="chars")
    block = result.messages[2]["content"][0]
    assert block["tool_use_id"] == "toolu_1"
    assert json.loads(block["content"])[-1].endswith("of 60 items omitted]")
    (change,) = result.report.changes
    assert isinstance(change, Truncated)
    assert (change.index, change.block, change.part) == (2, 0, None)


def test_head_tail_keeps_the_last_line_of_a_log() -> None:
    log = "".join(f"step {i} ok\n" for i in range(200)) + "error: disk full\n"
    messages = [
        {"role": "user", "content": "Why did it stop?"},
        {"role": "tool", "tool_call_id": "c1", "content": log},
    ]
    policy = Policy(text_mode=TextMode.HEAD_TAIL, strategies=(Strategy.TRUNCATE_TOOL_RESULTS,))
    result = fit(messages, 120, policy, counter="chars")
    content = result.messages[1]["content"]
    assert content.startswith("step 0 ok\n")
    assert content.endswith("error: disk full\n")
    assert "\n[truncated: " in content
    head = fit(messages, 120, Policy(strategies=(Strategy.TRUNCATE_TOOL_RESULTS,)), counter="chars")
    assert "error: disk full" not in head.messages[1]["content"]


def test_drop_oldest_keeps_pins(conversation: Conversation) -> None:
    policy = Policy(strategies=(Strategy.DROP_OLDEST,))
    result = fit(conversation, 30, policy, counter="chars")
    assert [m["role"] for m in result.messages] == ["system", "user"]
    assert all(isinstance(c, Dropped) for c in result.report.changes)


def test_summarize_callback_receives_messages(conversation: Conversation) -> None:
    seen: list[int] = []

    def summarize(messages: list[dict[str, Any]], max_tokens: int) -> str:
        seen.append(len(messages))
        assert max_tokens == 30
        return "The user asked about tokenizers."

    policy = Policy(strategies=(Strategy.SUMMARIZE, Strategy.DROP_OLDEST), summary_max_tokens=30)
    result = fit(conversation, 80, policy, counter="chars", summarize=summarize)
    assert seen
    assert seen[0] >= 1
    assert isinstance(result.report.changes[0], Summarized)
    assert result.messages[1]["content"] == "The user asked about tokenizers."


def test_summarizer_exception_is_the_cause(conversation: Conversation) -> None:
    def broken(_m: list[dict[str, Any]], _n: int) -> str:
        raise RuntimeError("provider down")

    policy = Policy(strategies=(Strategy.SUMMARIZE,))
    with pytest.raises(SummarizerError) as info:
        fit(conversation, 50, policy, counter="chars", summarize=broken)
    assert isinstance(info.value.__cause__, RuntimeError)


def test_custom_counter_matches_the_built_in_estimate(conversation: Conversation) -> None:
    def quarter(text: str) -> int:
        return -(-len(text) // 4)

    budget = fit(conversation, 100_000, counter="chars").report.tokens_before - 400
    built_in = fit(conversation, budget, counter="chars")
    custom = fit(conversation, budget, counter=quarter)
    assert custom.messages == built_in.messages
    assert custom.report.counter == "custom"
    assert custom.report.model_copy(update={"counter": "chars"}) == built_in.report


def test_counter_exception_is_the_cause(conversation: Conversation) -> None:
    def broken(_text: str) -> int:
        raise RuntimeError("tokenizer missing")

    with pytest.raises(CounterError) as info:
        fit(conversation, 50, counter=broken)
    assert isinstance(info.value.__cause__, RuntimeError)


@pytest.mark.parametrize("value", [-1, 1.5, "3", None])
def test_counter_must_return_a_non_negative_int(conversation: Conversation, value: object) -> None:
    with pytest.raises(CounterError):
        fit(conversation, 100_000, counter=lambda _text: value)  # type: ignore[arg-type,return-value]


def test_errors_are_typed(conversation: Conversation) -> None:
    with pytest.raises(BudgetUnreachableError):
        fit(conversation, 5, counter="chars")
    with pytest.raises(InvalidPolicyError):
        fit(conversation, 50, Policy(pin=(99,)), counter="chars")
    with pytest.raises(InvalidInputError):
        fit([{"content": "no role"}], 50, counter="chars")
    with pytest.raises(UnknownCounterError):
        fit(conversation, 50, counter="gpt2")  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="negative"):
        fit(conversation, -1)


def test_policy_is_validated_by_pydantic() -> None:
    with pytest.raises(ValidationError):
        Policy.model_validate({"pin_sytem": False})
    with pytest.raises(ValidationError):
        Policy(min_tool_result_tokens=-1)
    with pytest.raises(ValidationError):
        Policy.model_validate({"text_mode": "tail"})


def test_count_tokens_matches_counters() -> None:
    assert count_tokens("hello world") == 2
    assert count_tokens("abcdefgh", "chars") == 2
