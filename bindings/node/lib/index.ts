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
  ): { messages: string; report: string };
  countTokens(text: string, counter: string): number;
}

const native = createRequire(import.meta.url)("../native/index.cjs") as Native;

/** Summarises messages in at most `maxTokens` tokens. Called at most once per `fit`. */
export type Summarize = (messages: Message[], maxTokens: number) => string;

export interface FitOptions {
  /** Token counter. Default `o200k`. */
  counter?: Counter;
  /** Summariser used by the `summarize` strategy. */
  summarize?: Summarize;
}

export interface FitResult {
  messages: Message[];
  report: Report;
}

const FitArgsSchema = z.object({
  messages: z.array(MessageSchema),
  budget: z.int().nonnegative().max(0xffff_ffff),
  policy: PolicySchema,
  counter: CounterSchema,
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
      args.counter,
      callback,
    );
    return {
      messages: JSON.parse(out.messages) as Message[],
      report: ReportSchema.parse(JSON.parse(out.report)),
    };
  } catch (err) {
    throw fromNative(err, thrown);
  }
}

/** Counts tokens in `text` the same way `fit` does. */
export function countTokens(text: string, counter: Counter = "o200k"): number {
  return native.countTokens(text, CounterSchema.parse(counter));
}
