import { setTimeout as sleep } from "node:timers/promises";

import { describe, expect, it } from "vitest";

import { TailorError, fit, fitAsync, type Message, type Policy } from "../lib/index.js";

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

const DELAY_MS = 50;
const SUMMARY = "The user asked about tokenizers.";
const policy: Policy = { strategies: ["summarize", "drop_oldest"], summary_max_tokens: 30 };

/** An async summariser with a fixed delay that records each call. */
function fakeSummarizer(text: unknown = SUMMARY) {
  const calls: [number, number][] = [];
  const summarize = async (messages: Message[], maxTokens: number): Promise<string> => {
    calls.push([messages.length, maxTokens]);
    await sleep(DELAY_MS);
    return text as string;
  };
  return { calls, summarize };
}

async function failureOf(run: () => Promise<unknown>): Promise<TailorError> {
  try {
    await run();
  } catch (err) {
    if (err instanceof TailorError) return err;
    throw err;
  }
  throw new Error("did not throw");
}

describe("fitAsync", () => {
  it("gives the same result as fit with one awaited call", async () => {
    const fake = fakeSummarizer();
    const result = await fitAsync(conversation, 80, policy, { counter: "chars", summarize: fake.summarize });
    const expected = fit(conversation, 80, policy, { counter: "chars", summarize: () => SUMMARY });
    expect(result).toEqual(expected);
    expect(result.report.changes[0]?.action).toBe("summarized");
    expect(fake.calls).toHaveLength(1);
    expect(fake.calls[0]?.[1]).toBe(30);
  });

  it("does not block the event loop", async () => {
    const start = performance.now();
    await Promise.all(
      Array.from({ length: 4 }, () =>
        fitAsync(conversation, 80, policy, { counter: "chars", summarize: fakeSummarizer().summarize }),
      ),
    );
    expect(performance.now() - start).toBeLessThan(DELAY_MS * 3);
  });

  it("does not call the summariser when the conversation fits", async () => {
    const fake = fakeSummarizer();
    const result = await fitAsync(conversation, 100_000, policy, { counter: "chars", summarize: fake.summarize });
    expect(result.messages).toEqual(conversation);
    expect(fake.calls).toEqual([]);
  });

  it("is a plain fit without a summariser", async () => {
    const result = await fitAsync(conversation, 400, {}, { counter: "chars" });
    expect(result).toEqual(fit(conversation, 400, {}, { counter: "chars" }));
  });

  it("keeps a rejected summariser's error as the cause", async () => {
    const boom = new Error("provider down");
    const err = await failureOf(() =>
      fitAsync(
        conversation,
        50,
        { strategies: ["summarize"] },
        { counter: "chars", summarize: () => Promise.reject(boom) },
      ),
    );
    expect(err.kind).toBe("summarizer_failed");
    expect(err.message).toContain("provider down");
    expect(err.cause).toBe(boom);
  });

  it("rejects a summary that is not text", async () => {
    const fake = fakeSummarizer(42);
    const err = await failureOf(() =>
      fitAsync(conversation, 80, policy, { counter: "chars", summarize: fake.summarize }),
    );
    expect(err.kind).toBe("summarizer_failed");
    expect(err.cause).toBeInstanceOf(TypeError);
  });

  it("gives the summariser its own copy", async () => {
    const scribble = (messages: Message[]): Promise<string> => {
      messages.length = 0;
      return Promise.resolve(SUMMARY);
    };
    const result = await fitAsync(conversation, 80, policy, { counter: "chars", summarize: scribble });
    expect(result.messages[1]?.content).toBe(SUMMARY);
  });

  it("passes other errors through", async () => {
    const fake = fakeSummarizer();
    const err = await failureOf(() =>
      fitAsync(conversation, 5, policy, { counter: "chars", summarize: fake.summarize }),
    );
    expect(err.kind).toBe("budget_unreachable");
  });
});
