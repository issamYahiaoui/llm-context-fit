// Fit the example session with the Node binding and print what changed.
import { readFileSync } from "node:fs";

import { fit } from "llm-context-fit";

const session = JSON.parse(readFileSync(new URL("./agent-session.json", import.meta.url), "utf8"));
const { messages, report } = fit(session.messages, 10000, { strategies: ["drop_oldest"] });

console.log(`${report.tokens_before} -> ${report.tokens_after} tokens, ${messages.length} messages`);
for (const change of report.changes) console.log(`  #${change.index} ${change.action}: ${change.reason}`);
