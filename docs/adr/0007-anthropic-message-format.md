# 7. The Anthropic message format beside the OpenAI one

Status: accepted, 2026-12-07

## Context

Tailor was written for the OpenAI chat format: assistant `tool_calls`, then one `tool` message
per result with text content. The Anthropic Messages API puts tool calls in `tool_use`
content blocks of an assistant message and their results in `tool_result` blocks of the
next `user` message, possibly several in one message, each with string content or a list of
content parts. Before this change such messages were opaque: a large `tool_result` could only
be dropped, never cut, and a `tool_use` message could be dropped without its results, which
the API rejects.

## Decision

- **No format switch.** Both formats are recognised per message from their shape: a message
  calls tools if it has `tool_calls` or a `tool_use` block, and is a tool result if its role
  is `tool` or it has a `tool_result` block. Conversations that mix the two keep working.
- **Groups.** A message that calls tools is kept or dropped together with the tool-result
  messages right after it, in either format.
- **What is cut.** In an Anthropic message, each `tool_result` block's text is a separate
  cuttable piece: its string content, or each `text` part of its content list. Images, other
  blocks and the block's own fields are never changed. Every cut piece gets its own report
  entry with `block` (and `part` for a content list); token counts in the entry are for the
  whole message.
- **Counting.** A message with `tool_result` blocks costs the tokens of its content as JSON
  with every piece emptied, plus the tokens of each piece. That keeps cuts exact (a piece that
  loses N tokens lowers the message by N) and matches a fresh count of the output.
- **Pinning the last user message** skips messages that are only tool results, so in an
  Anthropic conversation the pinned message is the person's last question, not the latest
  `tool_result`.

## Consequences

- Plain OpenAI conversations give exactly the same output as before; the existing shared
  vectors did not change.
- The system prompt is a separate parameter in the Anthropic API, so it is not in the
  messages Tailor sees: subtract its tokens from the budget yourself.
- The summary message's role defaults to `system`; set `summary_role` to `user` for the
  Anthropic API.
- Dropping the oldest turns can leave an assistant message first. Pin the first user message
  if your provider needs the conversation to start with one.
- The pure-Python benchmark baseline still models only the OpenAI format the benchmark runs on.
