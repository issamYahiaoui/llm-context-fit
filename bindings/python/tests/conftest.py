import json
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[3]
VECTORS = sorted((ROOT / "tests" / "vectors").glob("*.json"))


def load_vectors() -> list[dict[str, Any]]:
    return [json.loads(p.read_text(encoding="utf-8")) for p in VECTORS]


@pytest.fixture
def conversation() -> list[dict[str, Any]]:
    rows = [{"id": i, "title": f"Result number {i}", "score": 0.5} for i in range(60)]
    return [
        {"role": "system", "content": "You are a search assistant."},
        {"role": "user", "content": "Find recent results about tokenizers."},
        {
            "role": "assistant",
            "content": None,
            "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "search", "arguments": "{}"}}
            ],
        },
        {"role": "tool", "tool_call_id": "c1", "content": json.dumps(rows)},
        {"role": "assistant", "content": "I found sixty results. The first is about BPE."},
        {"role": "user", "content": "Summarise the top three."},
    ]
