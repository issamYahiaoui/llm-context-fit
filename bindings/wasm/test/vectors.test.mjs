// Runs the shared test vectors through the WebAssembly build, loaded the way a Cloudflare
// Worker loads it: a compiled WebAssembly.Module handed to initSync, no fetch, no filesystem.
// Build first with `make wasm-test`; WASM_PKG points at another wasm-bindgen output.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, it } from "node:test";
import { pathToFileURL } from "node:url";

const root = resolve(import.meta.dirname, "..", "..", "..");
const pkg = resolve(process.env.WASM_PKG ?? join(root, "target", "wasm-test"));
const tailor = await import(pathToFileURL(join(pkg, "llm_context_fit_wasm.js")).href);
tailor.initSync({ module: new WebAssembly.Module(readFileSync(join(pkg, "llm_context_fit_wasm_bg.wasm"))) });

const dir = join(root, "tests", "vectors");
const vectors = readdirSync(dir)
  .filter((file) => file.endsWith(".json"))
  .sort()
  .map((file) => JSON.parse(readFileSync(join(dir, file), "utf8")));

/** `len` is the caller-supplied counter: one token per character (code point). */
const countLen = (text) => Array.from(text).length;

function fit(vector) {
  const count = vector.counter === "len" ? countLen : undefined;
  const counter = vector.counter === "len" ? "chars" : vector.counter;
  const summarize = vector.summary === null ? undefined : () => vector.summary;
  const out = tailor.fitJson(
    JSON.stringify(vector.input),
    vector.budget,
    JSON.stringify(vector.policy),
    counter,
    summarize,
    count,
  );
  return JSON.parse(out);
}

/** The stable error kind at the start of a thrown message. */
function kindOf(run) {
  try {
    run();
  } catch (err) {
    return err.message.split(":")[0];
  }
  assert.fail("expected the fit to throw");
}

describe("shared vectors through WebAssembly", () => {
  it("finds the vectors", () => {
    assert.ok(vectors.length >= 10);
  });

  for (const vector of vectors) {
    it(vector.name, () => {
      if ("error" in vector.expected) {
        assert.equal(kindOf(() => fit(vector)), vector.expected.error);
        return;
      }
      const result = fit(vector);
      assert.deepEqual(result.messages, vector.expected.messages);
      assert.deepEqual(result.report, vector.expected.report);
    });
  }
});

describe("JavaScript callbacks", () => {
  const chat = JSON.stringify([
    { role: "system", content: "Be brief." },
    { role: "user", content: "Hello there, how are you today?" },
  ]);

  it("a counter that throws fails the fit with counter_failed", () => {
    const count = () => {
      throw new Error("quota exceeded");
    };
    assert.throws(() => tailor.fitJson(chat, 1000, undefined, "chars", undefined, count), /^Error: counter_failed: .*quota exceeded/);
  });

  it("a counter that returns no number fails the fit", () => {
    const kind = kindOf(() => tailor.fitJson(chat, 1000, undefined, "chars", undefined, () => "seven"));
    assert.equal(kind, "counter_failed");
  });

  it("a summariser that throws fails the fit with summarizer_failed", () => {
    const vector = vectors.find((v) => v.summary !== null);
    const summarize = () => {
      throw new Error("model offline");
    };
    const run = () =>
      tailor.fitJson(JSON.stringify(vector.input), vector.budget, JSON.stringify(vector.policy), vector.counter, summarize);
    assert.equal(kindOf(run), "summarizer_failed");
  });

  it("lists the counters this build includes", () => {
    assert.ok(tailor.counterNames().includes("chars"));
    assert.equal(tailor.countTokens("abcd", "chars"), tailor.countTokens("abcd", "chars"));
  });
});
