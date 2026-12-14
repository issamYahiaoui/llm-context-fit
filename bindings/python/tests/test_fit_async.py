import asyncio
import time
from typing import Any

import pytest

from llm_context_fit import (
    BudgetUnreachableError,
    Policy,
    Strategy,
    Summarized,
    SummarizerError,
    fit,
    fit_async,
)

Conversation = list[dict[str, Any]]
DELAY_S = 0.05
SUMMARY = "The user asked about tokenizers."
POLICY = Policy(strategies=(Strategy.SUMMARIZE, Strategy.DROP_OLDEST), summary_max_tokens=30)


class FakeSummarizer:
    """An async summariser with a fixed delay that records each call."""

    def __init__(self, text: object = SUMMARY) -> None:
        self.text = text
        self.calls: list[tuple[int, int]] = []

    async def __call__(self, messages: list[dict[str, Any]], max_tokens: int) -> Any:
        self.calls.append((len(messages), max_tokens))
        await asyncio.sleep(DELAY_S)
        return self.text


def test_same_result_as_fit_with_one_awaited_call(conversation: Conversation) -> None:
    fake = FakeSummarizer()
    result = asyncio.run(fit_async(conversation, 80, POLICY, counter="chars", summarize=fake))
    expected = fit(conversation, 80, POLICY, counter="chars", summarize=lambda _m, _n: SUMMARY)
    assert result == expected
    assert isinstance(result.report.changes[0], Summarized)
    assert len(fake.calls) == 1
    assert fake.calls[0][1] == 30


def test_does_not_block_the_event_loop(conversation: Conversation) -> None:
    async def both() -> float:
        start = time.perf_counter()
        await asyncio.gather(
            *(
                fit_async(conversation, 80, POLICY, counter="chars", summarize=FakeSummarizer())
                for _ in range(4)
            )
        )
        return time.perf_counter() - start

    assert asyncio.run(both()) < DELAY_S * 3


def test_summariser_not_called_when_it_fits(conversation: Conversation) -> None:
    fake = FakeSummarizer()
    result = asyncio.run(fit_async(conversation, 100_000, POLICY, counter="chars", summarize=fake))
    assert result.messages == conversation
    assert fake.calls == []


def test_without_a_summariser_is_plain_fit(conversation: Conversation) -> None:
    result = asyncio.run(fit_async(conversation, 400, counter="chars"))
    assert result == fit(conversation, 400, counter="chars")


def test_summariser_exception_is_the_cause(conversation: Conversation) -> None:
    async def broken(_m: list[dict[str, Any]], _n: int) -> str:
        await asyncio.sleep(0)
        raise RuntimeError("provider down")

    policy = Policy(strategies=(Strategy.SUMMARIZE,))
    with pytest.raises(SummarizerError, match="provider down") as info:
        asyncio.run(fit_async(conversation, 50, policy, counter="chars", summarize=broken))
    assert isinstance(info.value.__cause__, RuntimeError)


def test_summariser_must_return_text(conversation: Conversation) -> None:
    fake = FakeSummarizer(text=42)
    with pytest.raises(SummarizerError) as info:
        asyncio.run(fit_async(conversation, 80, POLICY, counter="chars", summarize=fake))
    assert isinstance(info.value.__cause__, TypeError)


def test_summariser_gets_its_own_copy(conversation: Conversation) -> None:
    async def scribble(messages: list[dict[str, Any]], _n: int) -> str:
        messages.clear()
        return SUMMARY

    result = asyncio.run(fit_async(conversation, 80, POLICY, counter="chars", summarize=scribble))
    assert result.messages[1]["content"] == SUMMARY


def test_other_errors_pass_through(conversation: Conversation) -> None:
    fake = FakeSummarizer()
    with pytest.raises(BudgetUnreachableError):
        asyncio.run(fit_async(conversation, 5, POLICY, counter="chars", summarize=fake))
