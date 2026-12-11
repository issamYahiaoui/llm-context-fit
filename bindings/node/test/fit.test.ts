import { describe, expect, it } from "vitest";

import { TailorError, countTokens, fit, type Message } from "../lib/index.js";

const rows = Array.from({ length: 60 }, (_, i) => ({ id: i, title: `Result number ${String(i)}`, score: 0.5 }));
const conversation: Message[] = [
  { role: "system", content: "You are a search assistant." },
  { role: "user", content: "Find recent results about tokenizers." },
  {
    role: "assistant",
    content: null,
    tool_calls: [{ id: "c1", type: "function", function: { name: "search", arguments: "{}" } }],
  },
  { role: "tool", tool_call_id: "c1", content: JSON.stringify(rows) },
  { role: "assistant", content: "I found sixty results. The first is about BPE." },
  { role: "user", content: "Summarise the top three." },
];

const kindOf = (run: () => unknown): string => {
  try {
    run();
  } catch (err) {
    if (err instanceof TailorError) return err.kind;
    throw err;
  }
  throw new Error("did not throw");
};

describe("fit", () => {
  it("returns a conversation that fits unchanged", () => {
    const result = fit(conversation, 100_000, {}, { counter: "chars" });
    expect(result.messages).toEqual(conversation);
    expect(result.report.changes).toEqual([]);
  });

  it("cuts JSON tool results by whole items and keeps them parseable", () => {
    const before = fit(conversation, 100_000, {}, { counter: "chars" }).report.tokens_before;
    const result = fit(conversation, before - 400, {}, { counter: "chars" });
    const content = result.messages[3]?.content;
    expect(typeof content).toBe("string");
    const cut = JSON.parse(content as string) as unknown[];
    expect(cut.at(-1)).toMatch(/of 60 items omitted\]$/);
    expect(result.report.changes[0]).toMatchObject({ action: "truncated", kind: "json_array", total: 60 });
  });

  it("cuts inside an Anthropic tool_result block", () => {
    const messages: Message[] = [
      { role: "user", content: "Search." },
      { role: "assistant", content: [{ type: "tool_use", id: "toolu_1", name: "search", input: {} }] },
      { role: "user", content: [{ type: "tool_result", tool_use_id: "toolu_1", content: JSON.stringify(rows) }] },
      { role: "user", content: "Summarise the top three." },
    ];
    const before = fit(messages, 100_000, {}, { counter: "chars" }).report.tokens_before;
    const result = fit(messages, before - 300, {}, { counter: "chars" });
    const blocks = result.messages[2]?.content as { tool_use_id: string; content: string }[];
    expect(blocks[0]?.tool_use_id).toBe("toolu_1");
    const cut = JSON.parse(blocks[0]?.content ?? "") as unknown[];
    expect(cut.at(-1)).toMatch(/of 60 items omitted\]$/);
    expect(result.report.changes).toEqual([expect.objectContaining({ action: "truncated", index: 2, block: 0 })]);
  });

  it("keeps the head and the tail of a log with text_mode head_tail", () => {
    const log = Array.from({ length: 200 }, (_, i) => `step ${String(i)} ok\n`).join("") + "error: disk full\n";
    const messages: Message[] = [
      { role: "user", content: "Why did it stop?" },
      { role: "tool", tool_call_id: "c1", content: log },
    ];
    const strategies = ["truncate_tool_results" as const];
    const result = fit(messages, 120, { text_mode: "head_tail", strategies }, { counter: "chars" });
    const content = result.messages[1]?.content as string;
    expect(content.startsWith("step 0 ok\n")).toBe(true);
    expect(content.endsWith("error: disk full\n")).toBe(true);
    expect(content).toContain("\n[truncated: ");
    const head = fit(messages, 120, { strategies }, { counter: "chars" });
    expect(head.messages[1]?.content).not.toContain("error: disk full");
    expect(kindOf(() => fit(messages, 120, { text_mode: "tail" } as never))).toBe("invalid_policy");
  });

  it("drops oldest messages but keeps pins", () => {
    const result = fit(conversation, 30, { strategies: ["drop_oldest"] }, { counter: "chars" });
    expect(result.messages.map((m) => m.role)).toEqual(["system", "user"]);
  });

  it("passes messages to the summariser and keeps the thrown error as the cause", () => {
    const seen: number[] = [];
    const result = fit(
      conversation,
      80,
      { strategies: ["summarize", "drop_oldest"], summary_max_tokens: 30 },
      {
        counter: "chars",
        summarize: (messages, max) => {
          seen.push(messages.length, max);
          return "The user asked about tokenizers.";
        },
      },
    );
    expect(seen[1]).toBe(30);
    expect(result.report.changes[0]?.action).toBe("summarized");

    const boom = new Error("provider down");
    try {
      fit(
        conversation,
        50,
        { strategies: ["summarize"] },
        {
          counter: "chars",
          summarize: () => {
            throw boom;
          },
        },
      );
      expect.unreachable();
    } catch (err) {
      expect(err).toBeInstanceOf(TailorError);
      expect((err as TailorError).kind).toBe("summarizer_failed");
      expect((err as TailorError).cause).toBe(boom);
    }
  });

  it("uses a counter function the same way as the built-in estimate", () => {
    const quarter = (text: string): number => Math.ceil(Array.from(text).length / 4);
    const budget = fit(conversation, 100_000, {}, { counter: "chars" }).report.tokens_before - 400;
    const builtIn = fit(conversation, budget, {}, { counter: "chars" });
    const custom = fit(conversation, budget, {}, { counter: quarter });
    expect(custom.messages).toEqual(builtIn.messages);
    expect(custom.report).toEqual({ ...builtIn.report, counter: "custom" });
  });

  it("keeps the counter's error as the cause", () => {
    const boom = new Error("tokenizer missing");
    try {
      fit(
        conversation,
        50,
        {},
        {
          counter: () => {
            throw boom;
          },
        },
      );
      expect.unreachable();
    } catch (err) {
      expect(err).toBeInstanceOf(TailorError);
      expect((err as TailorError).kind).toBe("counter_failed");
      expect((err as TailorError).cause).toBe(boom);
    }
  });

  it.each([-1, 1.5, Number.NaN, "3", null])("rejects a counter that returns %s", (value) => {
    expect(kindOf(() => fit(conversation, 100_000, {}, { counter: () => value as number }))).toBe("counter_failed");
  });

  it("raises typed errors", () => {
    expect(kindOf(() => fit(conversation, 5, {}, { counter: "chars" }))).toBe("budget_unreachable");
    expect(kindOf(() => fit(conversation, 50, { pin: [99] }, { counter: "chars" }))).toBe("invalid_policy");
    expect(kindOf(() => fit(conversation, 50, { pin_sytem: true } as never))).toBe("invalid_policy");
    expect(kindOf(() => fit([{ content: "x" } as never], 50))).toBe("invalid_input");
    expect(kindOf(() => fit(conversation, -1))).toBe("invalid_input");
  });

  it("counts tokens", () => {
    expect(countTokens("hello world")).toBe(2);
    expect(countTokens("abcdefgh", "chars")).toBe(2);
  });
});
