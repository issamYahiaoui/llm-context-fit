# llm-context-fit (Python)

Python bindings for ✂️ Tailor: fit a conversation into a token budget without breaking it.

```python
from llm_context_fit import fit, Policy

result = fit(messages, budget=4000, policy=Policy(tool_result_max_tokens=800))
result.messages  # fitted OpenAI or Anthropic messages
result.report.changes  # every change and why
```

See the [repository README](https://github.com/issamYahiaoui/llm-context-fit) for the full documentation.
