"""Fit the example session with the Python binding and print what changed."""

import json
from pathlib import Path
from typing import Any

from llm_context_fit import Policy, Strategy, fit

session = json.loads(Path(__file__).with_name("agent-session.json").read_text())


def summarize(messages: list[dict[str, Any]], max_tokens: int) -> str:
    # Call your model here; this example returns a fixed summary.
    return f"Earlier: {len(messages)} messages about context length errors."


result = fit(
    session["messages"],
    budget=4000,
    policy=Policy(
        tool_result_max_tokens=1500,
        strategies=(Strategy.SUMMARIZE, Strategy.DROP_OLDEST),
    ),
    summarize=summarize,
)
report = result.report
print(f"{report.tokens_before} -> {report.tokens_after} tokens, {report.messages_after} messages")
for change in report.changes:
    print(f"  {change.action:<10} {change.reason}")
