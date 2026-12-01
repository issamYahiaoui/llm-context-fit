# llm-context-fit (Node)

Node bindings for ✂️ Tailor: fit a conversation into a token budget without breaking it.

```ts
import { fit } from "llm-context-fit";

const { messages, report } = fit(conversation, 4000, { tool_result_max_tokens: 800 });
for (const change of report.changes) console.log(change.action, change.reason);
```

The policy and the report are validated with Zod. Errors are `TailorError` with a stable
`kind` (`budget_unreachable`, `invalid_policy`, `invalid_input`, `unknown_counter`,
`summarizer_failed`). See the [repository README](https://github.com/issamYahiaoui/llm-context-fit).
