import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { TailorError, fit, type CountTokens, type Counter, type Message, type Policy } from "../lib/index.js";

interface Vector {
  name: string;
  budget: number;
  counter: Counter | "len";
  policy: Policy;
  summary: string | null;
  input: Message[];
  expected: { messages: Message[]; report: unknown } | { error: string };
}

const dir = join(import.meta.dirname, "..", "..", "..", "tests", "vectors");
const vectors = readdirSync(dir)
  .filter((f) => f.endsWith(".json"))
  .sort()
  .map((f) => JSON.parse(readFileSync(join(dir, f), "utf8")) as Vector);

/** `len` is the caller-supplied counter: one token per character (code point). */
const counterFor = (name: Counter | "len"): Counter | CountTokens =>
  name === "len" ? (text) => Array.from(text).length : name;

describe("shared vectors", () => {
  it("finds the vectors", () => {
    expect(vectors.length).toBeGreaterThanOrEqual(10);
  });

  it.each(vectors.map((v) => [v.name, v] as const))("%s", (_name, vector) => {
    const summary = vector.summary;
    const run = () =>
      fit(vector.input, vector.budget, vector.policy, {
        counter: counterFor(vector.counter),
        ...(summary === null ? {} : { summarize: () => summary }),
      });
    const expected = vector.expected;
    if ("error" in expected) {
      expect(run).toThrow(TailorError);
      try {
        run();
      } catch (err) {
        expect((err as TailorError).kind).toBe(expected.error);
      }
      return;
    }
    const result = run();
    expect(result.messages).toEqual(expected.messages);
    expect(result.report).toEqual(expected.report);
  });
});
