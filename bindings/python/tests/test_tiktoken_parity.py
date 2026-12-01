"""Token counts match the reference `tiktoken` package."""

import pytest

from llm_context_fit import count_tokens

tiktoken = pytest.importorskip("tiktoken")

SAMPLES = [
    "hello world",
    "The quick brown fox jumps over the lazy dog.",
    '{"id": 1, "items": [1, 2, 3], "name": "naïve café"}',
    "日本語のテキストとEnglish mixed.",
    "مرحبا بالعالم",
    "<|endoftext|> special tokens count as text",
    "    indented\n\tcode();\n",
]


@pytest.mark.parametrize(("ours", "theirs"), [("o200k", "o200k_base"), ("cl100k", "cl100k_base")])
def test_counts_match(ours: str, theirs: str) -> None:
    try:
        encoding = tiktoken.get_encoding(theirs)
    except Exception as err:
        pytest.skip(f"tiktoken encoding unavailable: {err}")
    for text in SAMPLES:
        assert count_tokens(text, ours) == len(encoding.encode_ordinary(text)), text  # type: ignore[arg-type]
