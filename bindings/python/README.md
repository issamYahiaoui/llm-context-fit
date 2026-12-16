# llm-context-fit (Python)

Python bindings for ✂️ Tailor: fit a conversation into a token budget without breaking it.

```python
from llm_context_fit import fit, Policy

result = fit(messages, budget=4000, policy=Policy(tool_result_max_tokens=800))
result.messages  # fitted OpenAI or Anthropic messages
result.report.changes  # every change and why
```

With a summariser that calls a model, `await fit_async(messages, 4000, policy, summarize=fn)`
takes an `async def fn(messages, max_tokens) -> str`.

## Install

Each [GitHub release](https://github.com/issamYahiaoui/llm-context-fit/releases) carries a
wheel for Linux x64, macOS arm64 and Windows x64 that works on any CPython 3.12 or newer.
Install the file for your platform directly, for example
`pip install llm_context_fit-<version>-cp312-abi3-manylinux_2_28_x86_64.whl`; pip fetches
pydantic from PyPI. Elsewhere, build from source with `make python`. Each exact encoding adds its tokenizer
table to the extension; `uv run maturin develop --release --no-default-features --features
o200k` leaves out cl100k, and `--no-default-features` alone keeps only the `chars` estimate.

See the [repository README](https://github.com/issamYahiaoui/llm-context-fit) for the full documentation.
