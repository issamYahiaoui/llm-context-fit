# 8. An async summariser in two passes over the sync core

Status: accepted, 2026-12-14

## Context

A summariser usually calls a model. In Python that is an `async def` function, in Node a
function that returns a promise. `fit` calls the summariser synchronously from inside the Rust
core, so an async one could not be used without blocking the event loop or starting a second
loop on another thread.

The core calls the summariser at most once per fit, and everything before that call is
deterministic: the same messages, budget, policy and counter always reach the summarise step
with the same messages to summarise and the same token limit.

## Decision

`fit_async` (Python) and `fitAsync` (Node) run in two passes over the existing synchronous
`fit`:

1. Run `fit` with a recording summariser. If the policy never reaches the summarise step, this
   is the result. Otherwise the recorder stores the messages and the token limit and stops the
   fit.
2. Await the user's summariser with a copy of those messages.
3. Run `fit` again with a summariser that returns the awaited text. It checks that it is asked
   for the same summary and fails loudly if not, which only happens when a custom counter is
   not deterministic.

Considered and rejected:

- **An async runtime in the core.** It would put tokio or a futures executor in a library with
  no I/O, and bridging it to asyncio and to the Node event loop is a lot of code in each
  binding for one call.
- **Pausing the fit as a resumable state.** It would split the use case into steps that every
  binding has to drive, for a callback that runs once.
- **Running the sync fit on a worker thread.** The Python callbacks need the interpreter on the
  caller's thread, and Node functions cannot be called from another thread without a
  thread-safe function; both block a thread for the length of a model call.

## Consequences

- No change to the core, the native modules or the WebAssembly build.
- When a summary is needed the fit runs twice, a few milliseconds each at 1k messages; the
  model call it waits for is usually hundreds of milliseconds. The benchmark measures it in
  its own row, against a fake with a fixed delay.
- Each pass blocks the event loop for the length of one synchronous fit.
- Errors keep the same types and kinds as `fit`: a summariser that fails or returns anything
  but a string raises `SummarizerError` in Python and a `TailorError` of kind
  `summarizer_failed` in Node, with the original error as the cause.
