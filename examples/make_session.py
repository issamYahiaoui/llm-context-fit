"""Writes `agent-session.json`: a synthetic but realistic recorded agent session.

A coding agent searches issues, reads a file, calls an API and answers. The tool results are
the kind that blow a context window: long JSON lists, a big object and a log file.
Deterministic, so the README numbers can be reproduced.
"""

import json
from pathlib import Path
from typing import Any

OUT = Path(__file__).with_name("agent-session.json")


def call(call_id: str, name: str, arguments: dict[str, Any]) -> dict[str, Any]:
    fn = {"name": name, "arguments": json.dumps(arguments)}
    return {
        "role": "assistant",
        "content": None,
        "tool_calls": [{"id": call_id, "type": "function", "function": fn}],
    }


def tool(call_id: str, content: Any) -> dict[str, Any]:
    text = content if isinstance(content, str) else json.dumps(content, indent=2)
    return {"role": "tool", "tool_call_id": call_id, "content": text}


def issues() -> list[dict[str, Any]]:
    labels = ["bug", "parser", "tokenizer", "docs", "perf"]
    return [
        {
            "number": 1000 + i,
            "title": f"Context overflow when tool output has {i * 10} rows",
            "state": "open" if i % 3 else "closed",
            "labels": [labels[i % 5], labels[(i + 2) % 5]],
            "comments": i % 7,
            "body": "The agent sent the whole tool result and the request failed with a "
            "context length error. Truncating the string cut the JSON in half.",
        }
        for i in range(120)
    ]


def source_file() -> str:
    lines = [
        "def truncate(text, limit):",
        "    # Cuts at a character limit. Breaks JSON.",
        "    return text[:limit]",
        "",
    ]
    for i in range(160):
        lines.append(f"def handler_{i}(event):")
        lines.append(f"    return process(event, retries={i % 4}, timeout={30 + i})")
        lines.append("")
    return "\n".join(lines)


def build_log() -> str:
    steps = [f"[{i:04d}] step {i} finished in {(i * 37) % 900} ms. Cache hit." for i in range(300)]
    return "\n".join(steps) + "\nBuild failed: test_truncate_json expected valid JSON."


def account() -> dict[str, Any]:
    return {
        "id": "acct_42",
        "plan": "team",
        "usage": {
            f"2026-11-{d:02d}": {"requests": d * 113, "tokens": d * 52_000} for d in range(1, 31)
        },
        "members": [{"id": f"u{i}", "role": "dev" if i % 4 else "admin"} for i in range(40)],
        "limits": {"context_window": 128_000, "max_output": 16_000},
    }


def main() -> None:
    messages: list[dict[str, Any]] = [
        {
            "role": "system",
            "content": "You are a coding agent. Use tools. Be precise and brief.",
        },
        {
            "role": "user",
            "content": "Why do our agent requests fail with context length errors?",
        },
        call("call_1", "search_issues", {"query": "context overflow", "limit": 120}),
        tool("call_1", issues()),
        {
            "role": "assistant",
            "content": "120 issues match. Most mention truncated tool output.",
        },
        {"role": "user", "content": "Show me the truncation code."},
        call("call_2", "read_file", {"path": "agent/truncate.py"}),
        tool("call_2", source_file()),
        {
            "role": "assistant",
            "content": "truncate() cuts at a character limit, so JSON breaks.",
        },
        {"role": "user", "content": "Check the last CI run and our account limits."},
        {
            "role": "assistant",
            "content": None,
            "tool_calls": [
                {
                    "id": "call_3",
                    "type": "function",
                    "function": {"name": "ci_log", "arguments": '{"run": 8812}'},
                },
                {
                    "id": "call_4",
                    "type": "function",
                    "function": {"name": "get_account", "arguments": "{}"},
                },
            ],
        },
        tool("call_3", build_log()),
        tool("call_4", account()),
        {
            "role": "assistant",
            "content": "CI fails on test_truncate_json. The window is 128k.",
        },
        {
            "role": "user",
            "content": "Summarise the cause and the fix in three sentences.",
        },
    ]
    OUT.write_text(json.dumps({"model": "gpt-4.1", "messages": messages}, indent=2) + "\n")


if __name__ == "__main__":
    main()
