import { z } from "zod";

/** Token counters `fit` understands. */
export const CounterSchema = z.enum(["o200k", "cl100k", "chars"]);
export type Counter = z.infer<typeof CounterSchema>;

/** One way of reducing a conversation, applied in the order the policy lists them. */
export const StrategySchema = z.enum([
  "truncate_tool_results",
  "truncate_tool_results_evenly",
  "summarize",
  "drop_oldest",
]);
export type Strategy = z.infer<typeof StrategySchema>;

/** Which part of a plain-text tool result survives a cut: the start, or the start and the end. */
export const TextModeSchema = z.enum(["head", "head_tail"]);
export type TextMode = z.infer<typeof TextModeSchema>;

const count = z.int().nonnegative();

/** How `fit` may change a conversation. Every field is optional. */
export const PolicySchema = z.strictObject({
  /** Pin every `system` and `developer` message. */
  pin_system: z.boolean().optional(),
  /** Pin the last `user` message. */
  pin_last_user: z.boolean().optional(),
  /** Extra message indices to pin. */
  pin: z.array(count).optional(),
  /** Pin the first N messages, not counting `system` and `developer` ones. */
  keep_first_n: count.optional(),
  /** Pin the last N messages, not counting `system` and `developer` ones. */
  keep_last_n: count.optional(),
  /** Cut every unpinned tool result to at most this many tokens, even under budget. */
  tool_result_max_tokens: z.int().positive().nullable().optional(),
  /** Never cut a tool result below this many tokens; drop it instead. */
  min_tool_result_tokens: count.optional(),
  /** Which part of a plain-text tool result a cut keeps. */
  text_mode: TextModeSchema.optional(),
  /** Token limit for the summary. */
  summary_max_tokens: z.int().positive().optional(),
  /** Role of the summary message. */
  summary_role: z.string().optional(),
  /** Strategies, in order. */
  strategies: z.array(StrategySchema).optional(),
});
export type Policy = z.infer<typeof PolicySchema>;

/** An OpenAI-style chat message. Unknown fields pass through. */
export const MessageSchema = z.looseObject({
  role: z.string(),
  content: z.unknown().optional(),
  name: z.string().optional(),
  tool_call_id: z.string().optional(),
  tool_calls: z.unknown().optional(),
  /** Input only: a pinned message is never dropped or changed. */
  pinned: z.boolean().optional(),
});
export type Message = z.infer<typeof MessageSchema>;

const TruncatedSchema = z.strictObject({
  action: z.literal("truncated"),
  index: count,
  /** Position of the Anthropic `tool_result` block in the message's content, when one was cut. */
  block: count.optional(),
  /** Position of the text part inside that block, when its content is a list. */
  part: count.optional(),
  role: z.string(),
  kind: z.enum(["json_array", "json_object", "json_compacted", "text"]),
  kept: count,
  total: count,
  unit: z.enum(["items", "fields", "chars"]),
  tokens_before: count,
  tokens_after: count,
  reason: z.string(),
});

const SummarizedSchema = z.strictObject({
  action: z.literal("summarized"),
  indices: z.array(count),
  tokens_before: count,
  tokens_after: count,
  reason: z.string(),
});

const DroppedSchema = z.strictObject({
  action: z.literal("dropped"),
  index: count,
  role: z.string(),
  tokens: count,
  reason: z.string(),
});

/** One change to the conversation. Indices refer to the input messages. */
export const ChangeSchema = z.discriminatedUnion("action", [TruncatedSchema, SummarizedSchema, DroppedSchema]);
export type Change = z.infer<typeof ChangeSchema>;

/** Every change `fit` made, and why. */
export const ReportSchema = z.strictObject({
  budget: count,
  counter: z.string(),
  tokens_before: count,
  tokens_after: count,
  messages_before: count,
  messages_after: count,
  changes: z.array(ChangeSchema),
});
export type Report = z.infer<typeof ReportSchema>;
