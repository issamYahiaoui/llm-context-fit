import fc from "fast-check";
import { describe, expect, it } from "vitest";

import { TailorError, fit, type Message } from "../lib/index.js";

const json = fc.jsonValue({ maxDepth: 3 });

const conversation = fc
  .array(
    fc.oneof(
      fc.record({ kind: fc.constant("user" as const), text: fc.string({ minLength: 1, maxLength: 80 }) }),
      fc.record({ kind: fc.constant("assistant" as const), text: fc.string({ minLength: 1, maxLength: 80 }) }),
      fc.record({ kind: fc.constant("tools" as const), results: fc.array(json, { minLength: 1, maxLength: 3 }) }),
    ),
    { minLength: 1, maxLength: 8 },
  )
  .map((turns) => {
    const out: Message[] = [{ role: "system", content: "Be brief." }];
    turns.forEach((turn, t) => {
      if (turn.kind === "tools") {
        const ids = turn.results.map((_, r) => `c${String(t)}_${String(r)}`);
        out.push({
          role: "assistant",
          content: null,
          tool_calls: ids.map((id) => ({ id, type: "function", function: { name: "f", arguments: "{}" } })),
        });
        turn.results.forEach((result, r) => {
          out.push({ role: "tool", tool_call_id: ids[r] ?? "", content: JSON.stringify(result) });
        });
      } else {
        out.push({ role: turn.kind, content: turn.text });
      }
    });
    return out;
  });

describe("guarantees through the Node binding", () => {
  it("never exceeds the budget, keeps pins, and cut JSON parses", () => {
    fc.assert(
      fc.property(conversation, fc.double({ min: 0, max: 1.1, noNaN: true }), (messages, share) => {
        const total = fit(messages, 1e9, {}, { counter: "chars" }).report.tokens_before;
        const budget = Math.floor(total * share);
        let result;
        try {
          result = fit(messages, budget, {}, { counter: "chars" });
        } catch (err) {
          expect(err).toBeInstanceOf(TailorError);
          expect((err as TailorError).kind).toBe("budget_unreachable");
          return;
        }
        expect(result.report.tokens_after).toBeLessThanOrEqual(budget);
        expect(result.messages[0]).toEqual(messages[0]);
        for (const m of result.messages.filter((x) => x.role === "tool")) {
          expect(() => JSON.parse(m.content as string) as unknown).not.toThrow();
        }
      }),
      { numRuns: 200 },
    );
  });

  it("holds the same guarantees with the evenly shared cut", () => {
    fc.assert(
      fc.property(conversation, fc.double({ min: 0, max: 1.1, noNaN: true }), (messages, share) => {
        const total = fit(messages, 1e9, {}, { counter: "chars" }).report.tokens_before;
        const budget = Math.floor(total * share);
        let result;
        try {
          result = fit(
            messages,
            budget,
            { strategies: ["truncate_tool_results_evenly", "drop_oldest"] },
            { counter: "chars" },
          );
        } catch (err) {
          expect((err as TailorError).kind).toBe("budget_unreachable");
          return;
        }
        expect(result.report.tokens_after).toBeLessThanOrEqual(budget);
        expect(result.messages[0]).toEqual(messages[0]);
        for (const m of result.messages.filter((x) => x.role === "tool")) {
          expect(() => JSON.parse(m.content as string) as unknown).not.toThrow();
        }
      }),
      { numRuns: 200 },
    );
  });
});
