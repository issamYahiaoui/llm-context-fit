// Example conversations for the playground. Each one shows a different part of fit():
// a structural JSON cut, dropping old turns, an evenly shared cut, and a text cut.

const call = (id, name, args) => ({
  role: "assistant",
  content: null,
  tool_calls: [{ id, type: "function", function: { name, arguments: JSON.stringify(args) } }],
});
const result = (id, value) => ({
  role: "tool",
  tool_call_id: id,
  content: typeof value === "string" ? value : JSON.stringify(value),
});

const customers = ["Acme", "Globex", "Initech", "Umbrella", "Hooli", "Vandelay", "Stark", "Wayne"];
const orders = (count, offset = 0) =>
  Array.from({ length: count }, (_, i) => ({
    id: `ORD-${1040 + offset + i}`,
    customer: customers[(i + offset) % customers.length],
    total: 120 + ((i * 137 + offset * 31) % 900),
    shipped: `2026-11-${String(10 + (i % 18)).padStart(2, "0")}`,
    late: i % 3 === 0,
  }));

const agentSession = [
  { role: "system", content: "You are an operations assistant. Answer from tool results only." },
  { role: "user", content: "Which orders shipped late last week?" },
  call("call_1", "search_orders", { week: "2026-W46", late: true }),
  result("call_1", orders(40)),
  { role: "assistant", content: "Fourteen orders shipped late; most were for Acme and Hooli." },
  { role: "user", content: "Which of those were over 500 dollars?" },
];

const topics = [
  ["How do I rotate an API key without downtime?", "Create the new key, deploy it beside the old one, switch traffic, then revoke the old key once no request uses it."],
  ["Should the key live in an environment variable?", "Yes, or in a secret manager the process reads at start. Never commit it."],
  ["How often should we rotate?", "Every 90 days is common, and at once after anyone with access leaves."],
  ["Can we automate the switch?", "A scheduled job can create the key and open a change for review; keep the revoke step manual."],
  ["What breaks if we revoke too early?", "Long-running workers that cached the old key start failing with 401 until they restart."],
  ["How do we find those workers?", "Log the key id, never the key, on every request and look for the old id before revoking."],
];
const longChat = [
  { role: "system", content: "You are a concise security engineer." },
  ...topics.flatMap(([question, answer]) => [
    { role: "user", content: question },
    { role: "assistant", content: answer },
  ]),
  { role: "user", content: "Summarise the rotation steps as a checklist." },
];

const sharedCut = [
  { role: "system", content: "You compare suppliers. Cite order ids." },
  { role: "user", content: "Compare this month's orders for our three regions." },
  call("call_eu", "orders_by_region", { region: "eu" }),
  result("call_eu", orders(30)),
  call("call_us", "orders_by_region", { region: "us" }),
  result("call_us", orders(12, 30)),
  call("call_apac", "orders_by_region", { region: "apac" }),
  result("call_apac", orders(6, 42)),
  { role: "user", content: "Which region had the most late orders?" },
];

const buildLog = [
  { role: "system", content: "You help fix failing builds." },
  { role: "user", content: "Why did the nightly build fail?" },
  call("call_log", "read_build_log", { job: "nightly", attempt: 3 }),
  result(
    "call_log",
    [
      "Checking out revision 4f2a9c1 on runner linux-x64-07.",
      "Restoring the dependency cache from the previous run took 41 seconds.",
      "Installing 312 packages from the lockfile finished without warnings.",
      "Compiling 1,204 source files with incremental builds turned off.",
      "Running the unit tests in 8 shards; shards 1 to 7 passed in under two minutes.",
      "Shard 8 timed out after 600 seconds while waiting for the payments sandbox.",
      "Retrying shard 8 once, as the pipeline allows, gave the same timeout.",
      "Uploading 14 MB of test reports and coverage data to the artifact store.",
      "Marking the build as failed because shard 8 did not finish.",
    ].join("\n"),
  ),
  { role: "user", content: "Is it our code or the sandbox?" },
];

const pretty = (value) => JSON.stringify(value, null, 2);

export const PRESETS = [
  {
    id: "agent",
    label: "Agent with a big tool result",
    budget: 360,
    messages: pretty(agentSession),
    policy: pretty({ strategies: ["truncate_tool_results", "drop_oldest"] }),
  },
  {
    id: "chat",
    label: "Long chat",
    budget: 160,
    messages: pretty(longChat),
    policy: pretty({ strategies: ["drop_oldest"] }),
  },
  {
    id: "evenly",
    label: "Three results, shared cut",
    budget: 520,
    messages: pretty(sharedCut),
    policy: pretty({ strategies: ["truncate_tool_results_evenly", "drop_oldest"] }),
  },
  {
    id: "log",
    label: "Build log",
    budget: 220,
    messages: pretty(buildLog),
    policy: pretty({ text_mode: "head_tail", strategies: ["truncate_tool_results", "drop_oldest"] }),
  },
];
