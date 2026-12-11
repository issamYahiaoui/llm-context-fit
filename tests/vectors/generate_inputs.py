"""Writes the input half of each shared test vector.

Run `python tests/vectors/generate_inputs.py`, then `make vectors` to fill in the expected
output from the Rust core. Review the diff before committing: the expected output is the
contract every binding is tested against.

The counter `len` is not a built-in name: each binding passes its own callable that returns
the number of characters (Unicode code points), and the expected output comes from the same
counter written in Rust.
"""

import json
from pathlib import Path
from typing import Any

HERE = Path(__file__).parent


def call(call_id: str, name: str = "search") -> dict[str, Any]:
    return {
        "role": "assistant",
        "content": None,
        "tool_calls": [
            {"id": call_id, "type": "function", "function": {"name": name, "arguments": "{}"}}
        ],
    }


def tool(call_id: str, content: Any) -> dict[str, Any]:
    text = content if isinstance(content, str) else json.dumps(content, separators=(",", ":"))
    return {"role": "tool", "tool_call_id": call_id, "content": text}


ROWS = [{"id": i, "title": f"Result {i}", "url": f"https://example.com/{i}"} for i in range(40)]
BUILD_LOG = (
    "$ cargo build --release\n"
    + "".join(f"   Compiling dependency-{i} v1.0.{i}\n" for i in range(80))
    + "error[E0308]: mismatched types in src/fit.rs:42: expected `usize`, found `i64`\n"
)
ISSUE = {
    "number": 42,
    "title": "Cut JSON breaks the parser",
    "state": "open",
    "labels": ["bug", "parser", "p1"],
    "body": "When the tool result is cut in the middle the JSON no longer parses. "
    "This happened twice in review. The fix is to cut whole records.",
    "comments": [{"author": f"user{i}", "text": f"Comment number {i}."} for i in range(25)],
    "reactions": {"+1": 12, "-1": 0, "heart": 3},
}
LOG = " ".join(f"Step {i} finished in {i * 7} ms." for i in range(80))
BASE = [
    {"role": "system", "content": "You are a careful research assistant."},
    {"role": "user", "content": "Find results about structural truncation."},
    call("c1"),
    tool("c1", ROWS),
    {"role": "assistant", "content": "I found forty results. The first three look relevant."},
    {"role": "user", "content": "Open the issue about cut JSON."},
    call("c2", "get_issue"),
    tool("c2", ISSUE),
    {"role": "assistant", "content": "Issue 42 says cut JSON breaks the parser."},
    {"role": "user", "content": "What should we do?"},
]


def tool_use(call_id: str, name: str = "search", text: str | None = None) -> dict[str, Any]:
    blocks: list[dict[str, Any]] = [{"type": "text", "text": text}] if text else []
    blocks.append({"type": "tool_use", "id": call_id, "name": name, "input": {}})
    return {"role": "assistant", "content": blocks}


def tool_result(call_id: str, content: Any, as_parts: bool = False) -> dict[str, Any]:
    text = content if isinstance(content, str) else json.dumps(content, separators=(",", ":"))
    body: Any = [{"type": "text", "text": text}] if as_parts else text
    return {"type": "tool_result", "tool_use_id": call_id, "content": body}


def results(*blocks: dict[str, Any]) -> dict[str, Any]:
    return {"role": "user", "content": list(blocks)}


ANTHROPIC = [
    {"role": "user", "content": "Find results about structural truncation."},
    tool_use("toolu_1", text="Searching."),
    results(tool_result("toolu_1", ROWS)),
    {"role": "assistant", "content": "I found forty results. The first three look relevant."},
    {"role": "user", "content": "Open the issue about cut JSON."},
    tool_use("toolu_2", "get_issue"),
    results(tool_result("toolu_2", ISSUE, as_parts=True)),
    {"role": "assistant", "content": "Issue 42 says cut JSON breaks the parser."},
    {"role": "user", "content": "What should we do?"},
]

VECTORS: list[dict[str, Any]] = [
    {"name": "fits_unchanged", "budget": 100000, "input": BASE},
    {"name": "json_array_cut_by_items", "budget": 900, "input": BASE},
    {"name": "json_object_cut_by_fields", "budget": 300, "input": BASE},
    {
        "name": "drop_oldest_only",
        "budget": 120,
        "policy": {"strategies": ["drop_oldest"]},
        "input": BASE,
    },
    {
        "name": "tool_group_dropped_together",
        "budget": 600,
        "policy": {"strategies": ["drop_oldest"]},
        "input": BASE,
    },
    {
        "name": "cap_applies_under_budget",
        "budget": 100000,
        "policy": {"tool_result_max_tokens": 80},
        "input": BASE,
    },
    {
        "name": "text_cut_at_sentences",
        "budget": 120,
        "input": [
            {"role": "user", "content": "Show the build log."},
            call("c1", "logs"),
            tool("c1", LOG),
        ],
    },
    {
        "name": "pretty_json_compacted",
        "budget": 140,
        "input": [
            {"role": "user", "content": "Fetch it."},
            call("c1", "fetch"),
            tool("c1", json.dumps({"a": list(range(30)), "b": {"c": "d"}}, indent=4)),
        ],
    },
    {
        "name": "nested_element_partially_kept",
        "budget": 90,
        "input": [
            {"role": "user", "content": "Get the report."},
            call("c1", "report"),
            tool("c1", [{"title": "Quarterly", "rows": list(range(300))}]),
        ],
    },
    {
        "name": "summarize_oldest",
        "budget": 200,
        "summary": "Earlier: the user searched for structural truncation and opened issue 42.",
        "policy": {"strategies": ["summarize", "drop_oldest"], "summary_max_tokens": 40},
        "input": BASE,
    },
    {
        "name": "explicit_pins",
        "budget": 150,
        "policy": {"pin": [4], "strategies": ["drop_oldest"]},
        "input": [*BASE[:1], {**BASE[1], "pinned": True}, *BASE[2:]],
    },
    {
        "name": "keep_first_n",
        "budget": 150,
        "policy": {"keep_first_n": 1, "strategies": ["drop_oldest"]},
        "input": BASE,
    },
    {
        "name": "keep_last_n",
        "budget": 600,
        "policy": {"keep_last_n": 3, "strategies": ["truncate_tool_results_evenly", "drop_oldest"]},
        "input": BASE,
    },
    {
        "name": "budget_unreachable",
        "budget": 10,
        "input": BASE,
    },
    {
        "name": "json_string_literal_stays_valid",
        "budget": 80,
        "input": [
            {"role": "user", "content": "Read the note."},
            call("c1", "read"),
            tool("c1", json.dumps("The note is long. " * 30)),
        ],
    },
    {
        "name": "evenly_shared_cut",
        "budget": 600,
        "policy": {"strategies": ["truncate_tool_results_evenly", "drop_oldest"]},
        "input": [
            {"role": "user", "content": "Search three sources."},
            call("c1"),
            tool("c1", ROWS[:10]),
            call("c2"),
            tool("c2", ROWS[:20]),
            call("c3"),
            tool("c3", ROWS[:40]),
            {"role": "user", "content": "Compare them."},
        ],
    },
    {"name": "o200k_json_array", "budget": 700, "counter": "o200k", "input": BASE},
    {
        "name": "unicode_text",
        "budget": 100,
        "input": [
            {"role": "user", "content": "要約して"},
            call("c1", "read"),
            tool("c1", "これは長い文書です。" * 40 + " Ende des Textes. Fin du texte!"),
        ],
    },
    {
        "name": "head_tail_build_log",
        "budget": 160,
        "policy": {"text_mode": "head_tail", "strategies": ["truncate_tool_results"]},
        "input": [
            {"role": "user", "content": "Why did the build fail?"},
            call("c1", "build"),
            tool("c1", BUILD_LOG),
        ],
    },
    {"name": "anthropic_tool_result_cut", "budget": 700, "input": ANTHROPIC},
    {
        "name": "anthropic_tool_use_pair_dropped",
        "budget": 600,
        "policy": {"strategies": ["drop_oldest"]},
        "input": ANTHROPIC,
    },
    {
        "name": "anthropic_parallel_results_evenly",
        "budget": 400,
        "policy": {"strategies": ["truncate_tool_results_evenly", "drop_oldest"]},
        "input": [
            {"role": "user", "content": "Search two sources and read the log."},
            {
                "role": "assistant",
                "content": [
                    {"type": "tool_use", "id": "toolu_a", "name": "search", "input": {}},
                    {"type": "tool_use", "id": "toolu_b", "name": "logs", "input": {}},
                ],
            },
            results(
                tool_result("toolu_a", ROWS[:30]),
                tool_result("toolu_b", LOG, as_parts=True),
                {"type": "text", "text": "Both came back."},
            ),
        ],
    },
    {"name": "custom_counter_json_array", "budget": 3600, "counter": "len", "input": BASE},
    {
        "name": "custom_counter_text",
        "budget": 400,
        "counter": "len",
        "input": [
            {"role": "user", "content": "Summarise the notes 📝"},
            call("c1", "read"),
            tool("c1", "Erledigt ✅. Weiter mit 🚀 Schritt zwei. " * 30),
        ],
    },
]


def main() -> None:
    for vector in VECTORS:
        path = HERE / f"{vector['name']}.json"
        existing: dict[str, Any] = json.loads(path.read_text()) if path.exists() else {}
        out = {
            "name": vector["name"],
            "budget": vector["budget"],
            "counter": vector.get("counter", "chars"),
            "policy": vector.get("policy", {}),
            "summary": vector.get("summary"),
            "input": vector["input"],
            "expected": existing.get("expected"),
        }
        path.write_text(json.dumps(out, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
