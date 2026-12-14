/**
 * Fit a conversation into a token budget without breaking it.
 *
 * ```ts
 * import { fit } from "llm-context-fit";
 * const { messages, report } = fit(conversation, 4000, { tool_result_max_tokens: 800 });
 * ```
 */
import { createRequire } from "node:module";

import { z } from "zod";

import { TailorError, fromNative } from "./errors.js";
import {
  CounterSchema,
  MessageSchema,
  PolicySchema,
  ReportSchema,
  type Counter,
  type Message,
  type Policy,
  type Report,
} from "./models.js";

export * from "./errors.js";
export * from "./models.js";

interface Native {
  fitJson(
    messagesJson: string,
    budget: number,
    policyJson: string | null,
    counter: string,
    summarize: ((messagesJson: string, maxTokens: number) => string) | null,
    count: ((text: string) => number) | null,
  ): { messages: string; report: string };
  countTokens(text: string, counter: string): number;
}

const native = createRequire(import.meta.url)("../native/index.cjs") as Native;

/** Summarises messages in at most `maxTokens` tokens. Called at most once per `fit`. */
export type Summarize = (messages: Message[], maxTokens: number) => string;

/**
 * A summariser that returns a promise, for one that calls a model. Called at most once per
 * `fitAsync`.
 */
export type SummarizeAsync = (messages: Message[], maxTokens: number) => Promise<string>;

/**
 * A token counter of your own: text in, a non-negative integer out. Use it for models whose
 * tokenizer is not built in, such as Anthropic or Gemini models.
 */
export type CountTokens = (text: string) => number;

export interface FitOptions {
  /**
   * A built-in counter name, or your own `CountTokens` function. Default `o200k`.
   * The report names a function `custom`; if it throws or returns anything but a
   * non-negative integer, `fit` throws a `TailorError` of kind `counter_failed`.
   */
  counter?: Counter | CountTokens;
  /** Summariser used by the `summarize` strategy. */
  summarize?: Summarize;
}

export interface FitAsyncOptions {
  /** As in `FitOptions`. */
  counter?: Counter | CountTokens;
  /** Summariser used by the `summarize` strategy; awaited without blocking the event loop. */
  summarize?: SummarizeAsync;
}

export interface FitResult {
  messages: Message[];
  report: Report;
}

const FitArgsSchema = z.object({
  messages: z.array(MessageSchema),
  budget: z.int().nonnegative().max(0xffff_ffff),
  policy: PolicySchema,
  counter: z.union([CounterSchema, z.custom<CountTokens>((value) => typeof value === "function")]),
});

/**
 * Fits OpenAI-style chat `messages` into `budget` tokens.
 * Throws `TailorError` when the budget cannot be met or the input is invalid.
 */
export function fit(
  messages: readonly Message[],
  budget: number,
  policy: Policy = {},
  options: FitOptions = {},
): FitResult {
  const parsed = FitArgsSchema.safeParse({ messages, budget, policy, counter: options.counter ?? "o200k" });
  if (!parsed.success) {
    const kind = parsed.error.issues.some((i) => i.path[0] === "policy") ? "invalid_policy" : "invalid_input";
    throw new TailorError(kind, z.prettifyError(parsed.error));
  }
  const args = parsed.data;
  let thrown: unknown;
  const userCount = typeof args.counter === "function" ? args.counter : null;
  const count = userCount
    ? (text: string): number => {
        try {
          return checkedCount(userCount(text));
        } catch (err) {
          thrown ??= err;
          throw err;
        }
      }
    : null;
  const user = options.summarize;
  const callback = user
    ? (messagesJson: string, maxTokens: number): string => {
        try {
          return user(JSON.parse(messagesJson) as Message[], maxTokens);
        } catch (err) {
          thrown = err;
          throw err;
        }
      }
    : null;
  try {
    const out = native.fitJson(
      JSON.stringify(args.messages),
      args.budget,
      JSON.stringify(args.policy),
      typeof args.counter === "string" ? args.counter : "o200k",
      callback,
      count,
    );
    return {
      messages: JSON.parse(out.messages) as Message[],
      report: ReportSchema.parse(JSON.parse(out.report)),
    };
  } catch (err) {
    throw fromNative(err, thrown);
  }
}

/** Stops the first pass of `fitAsync` where the policy asks for a summary. */
class SummaryRequested extends Error {}

/**
 * `fit` with a summariser that returns a promise.
 *
 * The fit runs once up to the summarise step and records what to summarise; the summariser
 * is awaited; then the fit runs again with its text. Without a summariser, or when the
 * policy never reaches that step, it is one plain `fit`. A summariser that rejects, or
 * resolves to anything but a string, throws a `TailorError` of kind `summarizer_failed`
 * with that error as the cause.
 */
export async function fitAsync(
  messages: readonly Message[],
  budget: number,
  policy: Policy = {},
  options: FitAsyncOptions = {},
): Promise<FitResult> {
  const { counter, summarize } = options;
  if (!summarize) return fit(messages, budget, policy, { counter });
  let requested: { json: string; maxTokens: number } | undefined;
  const stop = new SummaryRequested();
  try {
    return fit(messages, budget, policy, {
      counter,
      summarize: (inputs, maxTokens) => {
        requested = { json: JSON.stringify(inputs), maxTokens };
        throw stop;
      },
    });
  } catch (err) {
    if (!requested || !(err instanceof TailorError) || err.cause !== stop) throw err;
  }
  const { json, maxTokens } = requested;
  const text = await summarizeOnce(summarize, JSON.parse(json) as Message[], maxTokens);
  return fit(messages, budget, policy, {
    counter,
    summarize: (again, againMax) => {
      if (JSON.stringify(again) !== json || againMax !== maxTokens) {
        throw new Error("the second pass asked for a different summary; is the counter deterministic?");
      }
      return text;
    },
  });
}

async function summarizeOnce(summarize: SummarizeAsync, inputs: Message[], maxTokens: number): Promise<string> {
  let text: unknown;
  try {
    text = await summarize(inputs, maxTokens);
  } catch (err) {
    const reason = err instanceof Error ? err.message : String(err);
    throw new TailorError("summarizer_failed", `summariser failed: ${reason}`, { cause: err });
  }
  if (typeof text !== "string") {
    const cause = new TypeError(`summariser must return a string, got ${typeof text}`);
    throw new TailorError("summarizer_failed", `summariser failed: ${cause.message}`, { cause });
  }
  return text;
}

/** Passes a count through, or throws when it is not a non-negative 32-bit integer. */
function checkedCount(tokens: unknown): number {
  if (typeof tokens === "number" && Number.isInteger(tokens) && tokens >= 0 && tokens <= 0xffff_ffff) {
    return tokens;
  }
  throw new TypeError(`counter must return a non-negative integer, got ${String(tokens)}`);
}

/** Counts tokens in `text` the same way `fit` does. */
export function countTokens(text: string, counter: Counter = "o200k"): number {
  return native.countTokens(text, CounterSchema.parse(counter));
}
