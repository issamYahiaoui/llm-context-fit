# llm-context-fit (Node)

Node bindings for ✂️ Tailor: fit a conversation into a token budget without breaking it.

```ts
import { fit } from "llm-context-fit";

const { messages, report } = fit(conversation, 4000, { tool_result_max_tokens: 800 });
for (const change of report.changes) console.log(change.action, change.reason);
```

The policy and the report are validated with Zod. Errors are `TailorError` with a stable
`kind` (`budget_unreachable`, `invalid_policy`, `invalid_input`, `unknown_counter`,
`summarizer_failed`, `counter_failed`).

With a summariser that calls a model, `await fitAsync(conversation, 4000, policy, { summarize })`
takes a function that returns a promise of the summary text.

## Install

Each [GitHub release](https://github.com/issamYahiaoui/llm-context-fit/releases) carries
`llm-context-fit-<version>.tgz` with the addons for Linux x64 (glibc 2.17+), macOS arm64 and
Windows x64. `npm install ./llm-context-fit-<version>.tgz` loads the right one at runtime.
Elsewhere, build from source with `make node`. Each exact encoding adds its tokenizer table
to the addon; `pnpm exec napi build --platform --release --output-dir native
--no-default-features --features o200k` leaves out cl100k, and `--no-default-features` alone
keeps only the `chars` estimate, for a much smaller addon.

See the [repository README](https://github.com/issamYahiaoui/llm-context-fit).
