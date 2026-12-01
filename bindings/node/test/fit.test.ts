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
