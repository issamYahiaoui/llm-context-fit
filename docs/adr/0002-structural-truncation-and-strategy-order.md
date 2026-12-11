# 2. Structural truncation, and the order strategies run in

Status: accepted, 2026-12-01

## Context

Cutting a tool result at a character limit breaks its JSON; the model then sees a syntax
error instead of data. Dropping an assistant message that calls a tool without its results
(or the reverse) makes the provider reject the request.

## Decision

- **JSON is cut by whole units.** Arrays keep a prefix of elements and end with
  `"[truncated: N of M items omitted]"`; objects keep a prefix of fields and add
  `"_truncated": "N of M fields omitted"` (`_tailor_truncated` if the key exists). The element
  at the cut may be kept in part, cut the same way, when at least 8 tokens are left. A JSON
  string is cut inside its quotes. Numbers, booleans and null are never cut.
- **Text is cut at a sentence end**, then a word end, then a character, and ends with
  `" [truncated: N of M chars omitted]"`. With `text_mode: "head_tail"` the start and the end
  are kept, one unit added to each side in turn (a sentence or line, then a word, then a
  character), and the note sits between them, on its own line when the cut spans a line
  break. The tail keeps the indentation of its first line. Logs put the error last, so
  keeping only the head would drop the line the model needs.
- **The result always parses and always fits**: every candidate is serialised and counted
  exactly before it is accepted.
- **Groups.** An assistant message with `tool_calls` and the `tool` messages after it are kept
  or removed together.
- **Order.** Pinning first (system and developer messages, the last user message, explicit
  pins, `"pinned": true`), then the optional per-result cap, then the policy's strategies in
  order, stopping as soon as the conversation fits. Defaults: cut tool results oldest first
  down to `min_tool_result_tokens`, then summarise the oldest unpinned run (if a summariser is
  given), then drop the oldest unpinned groups.
- **Strategy pattern.** Each strategy is one method on the run, selected by the policy list;
  adding one means adding a variant and a method.

## Consequences

- Oldest-first cutting can shrink an old result to a stub while a newer one stays whole. That
  is deliberate (recent context is usually worth more) and visible in the report.
- `truncate_tool_results_evenly` is the alternative: every cuttable tool result gets the
  token target `size × (shrinkable − excess) / shrinkable`, rounded down, never below
  `min_tool_result_tokens`, so each keeps the same fraction of itself. Results that reach the
  floor stop shrinking and the remaining excess is shared again among the others, for at most
  eight rounds. Cuts are still whole records, so a result can land a little under its target.
- If pinned messages alone exceed the budget, `fit` fails with `budget_unreachable` rather
  than touch them.
