"""Random conversations through the binding: the spec guarantees hold, and the pure-Python
baseline agrees with the Rust core on every one."""

import json
from typing import Any

from hypothesis import given, settings
from hypothesis import strategies as st

import reference
from llm_context_fit import BudgetUnreachableError, Policy, Strategy, fit

json_values = st.recursive(
    st.none() | st.booleans() | st.integers(-1000, 10**6) | st.text("ab .!?é", max_size=40),
    lambda inner: (
        st.lists(inner, max_size=20)
        | st.dictionaries(st.text("abcdefgh_", min_size=1, max_size=8), inner, max_size=12)
    ),
    max_leaves=120,
)


@st.composite
def conversations(draw: st.DrawFn) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = [{"role": "system", "content": "Be brief."}]
    for t in range(draw(st.integers(1, 8))):
        kind = draw(st.sampled_from(["user", "assistant", "tools"]))
        if kind == "tools":
            n = draw(st.integers(1, 3))
            calls = [
                {
                    "id": f"c{t}_{r}",
                    "type": "function",
                    "function": {"name": "f", "arguments": "{}"},
                }
                for r in range(n)
            ]
            out.append({"role": "assistant", "content": None, "tool_calls": calls})
            for r in range(n):
                content = json.dumps(draw(json_values), ensure_ascii=False)
                out.append({"role": "tool", "tool_call_id": f"c{t}_{r}", "content": content})
        else:
            out.append({"role": kind, "content": draw(st.text("abc .", min_size=1, max_size=80))})
    return out


@settings(max_examples=200, deadline=None)
@given(conversations(), st.floats(0, 1.1), st.sampled_from([None, 20, 200]))
def test_guarantees_and_parity(
    messages: list[dict[str, Any]], share: float, cap: int | None
) -> None:
    total = fit(messages, 10**9, counter="chars").report.tokens_before
    budget = int(total * share)
    policy = Policy(tool_result_max_tokens=cap)
    try:
        result = fit(messages, budget, policy, counter="chars")
    except BudgetUnreachableError:
        try:
            reference.fit(
                messages, budget, reference.Policy(tool_result_max_tokens=cap), reference.chars
            )
        except reference.Unreachable:
            return
        raise AssertionError("reference reached the budget but the core did not") from None
    assert result.report.tokens_after <= budget
    assert result.messages[0] == messages[0], "pinned system message kept"
    for m in result.messages:
        if m["role"] == "tool":
            json.loads(m["content"])
    ref_messages, ref_report = reference.fit(
        messages, budget, reference.Policy(tool_result_max_tokens=cap), reference.chars
    )
    assert ref_messages == result.messages
    assert {**ref_report, "counter": "chars"} == result.report.model_dump(
        mode="json", exclude_none=True
    )


@settings(max_examples=200, deadline=None)
@given(conversations(), st.floats(0, 1.1), st.integers(0, 64))
def test_evenly_strategy_guarantees(
    messages: list[dict[str, Any]], share: float, floor: int
) -> None:
    total = fit(messages, 10**9, counter="chars").report.tokens_before
    budget = int(total * share)
    policy = Policy(
        strategies=(Strategy.TRUNCATE_TOOL_RESULTS_EVENLY, Strategy.DROP_OLDEST),
        min_tool_result_tokens=floor,
    )
    try:
        result = fit(messages, budget, policy, counter="chars")
    except BudgetUnreachableError:
        return
    assert result.report.tokens_after <= budget
    assert result.messages[0] == messages[0], "pinned system message kept"
    for m in result.messages:
        if m["role"] == "tool":
            json.loads(m["content"])
