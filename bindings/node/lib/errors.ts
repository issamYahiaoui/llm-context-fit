/** Stable error kinds, shared with the Rust core and the Python binding. */
export type TailorErrorKind =
  | "budget_unreachable"
  | "invalid_policy"
  | "invalid_input"
  | "unknown_counter"
  | "summarizer_failed"
  | "counter_failed";

const KINDS: readonly TailorErrorKind[] = [
  "budget_unreachable",
  "invalid_policy",
  "invalid_input",
  "unknown_counter",
  "summarizer_failed",
  "counter_failed",
];

/** Raised by `fit` when the budget cannot be met or the input is invalid. */
export class TailorError extends Error {
  override readonly name = "TailorError";

  constructor(
    readonly kind: TailorErrorKind,
    message: string,
    options?: { cause?: unknown },
  ) {
    super(message, options);
  }
}

/** Maps an error from the native addon (`"<kind>: <message>"`) to a `TailorError`. */
export function fromNative(err: unknown, cause?: unknown): unknown {
  if (!(err instanceof Error)) return err;
  const match = /^([a-z_]+): (.*)$/s.exec(err.message);
  const kind = KINDS.find((k) => k === match?.[1]);
  if (!kind || !match) return err;
  return new TailorError(kind, match[2] ?? err.message, { cause: cause ?? err });
}
