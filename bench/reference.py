"""A pure-Python equivalent of the Rust core, used as the benchmark baseline.

It implements the same algorithm and produces the same output on the shared test vectors
(checked in `bindings/python/tests/test_reference.py`), so the benchmark compares like with
like. It is not part of the package.
"""

from __future__ import annotations

import json
import math
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any, cast

MESSAGE_OVERHEAD = 3
REPLY_OVERHEAD = 3
MIN_PARTIAL_TOKENS = 8
MAX_SHRINK_STEPS = 8

Count = Callable[[str], int]
Msg = dict[str, Any]


def chars(text: str) -> int:
    return math.ceil(len(text) / 4)


def dumps(value: Any) -> str:
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


class Unreachable(Exception):
    pass


# --- search -----------------------------------------------------------------------------


def gallop[T](length: int, probe: Callable[[int], T | None]) -> tuple[int, T] | None:
    """Largest i < length with probe(i) not None: probes 1, 2, 4, ... then bisects."""
    if length == 0:
        return None
    first = probe(0)
    if first is None:
        return None
    best: tuple[int, T] = (0, first)
    nxt = 1
    while nxt < length:
        found = probe(nxt)
        if found is None:
            break
        best = (nxt, found)
        nxt *= 2
    lo, hi = best[0] + 1, min(nxt, length)
    while lo < hi:
        mid = (lo + hi) // 2
        found = probe(mid)
        if found is None:
            hi = mid
        else:
            best, lo = (mid, found), mid + 1
    return best


# --- text -------------------------------------------------------------------------------


FULL_WIDTH_ENDS = "\u3002\uff01\uff1f"


def text_marker(omitted: int, total: int) -> str:
    return f" [truncated: {omitted} of {total} chars omitted]"


def sentence_ends(text: str) -> list[int]:
    out: list[int] = []
    n = len(text)
    for i, c in enumerate(text):
        nxt_space = i + 1 >= n or text[i + 1].isspace()
        if (c in ".!?" and nxt_space) or c in FULL_WIDTH_ENDS:
            out.append(i + 1)
        elif c == "\n" and i > 0:
            out.append(i)
    return sorted(set(out))


def word_ends(text: str) -> list[int]:
    out: list[int] = []
    prev_space = True
    for i, c in enumerate(text):
        space = c.isspace()
        if space and not prev_space:
            out.append(i)
        prev_space = space
    return out


def truncate_text(
    text: str, target: int, count: Count, known: int | None = None
) -> tuple[str, int, int, int]:
    """Returns (content, tokens, kept_chars, total_chars)."""
    total = len(text)
    tokens = count(text) if known is None else known
    if tokens <= target:
        return text, tokens, total, total

    def fits(end: int) -> tuple[str, int, int] | None:
        kept = text[:end].rstrip()
        candidate = kept + text_marker(total - len(kept), total)
        n = count(candidate)
        return (candidate, n, len(kept)) if n <= target else None

    for cuts in (sentence_ends(text), word_ends(text), list(range(1, len(text)))):
        found = gallop(len(cuts), lambda i, c=cuts: fits(c[i]))
        if found:
            best = found[1]
            return best[0], best[1], best[2], total
    return text_fallback(total, target, count)


def text_fallback(total: int, target: int, count: Count) -> tuple[str, int, int, int]:
    for fallback in ("[truncated]", ""):
        if count(fallback) <= target:
            return fallback, count(fallback), 0, total
    return "", 0, 0, total


def sentence_starts(text: str) -> list[int]:
    out: set[int] = set()
    for end in sentence_ends(text):
        rest = text[end:]
        run = len(rest) - len(rest.lstrip())
        newline = rest.rfind("\n", 0, run)
        start = end + (newline + 1 if newline >= 0 else run)
        if start > 0 and text[start:].strip():
            out.add(start)
    return sorted(out)


def word_starts(text: str) -> list[int]:
    return [i for i in range(1, len(text)) if not text[i].isspace() and text[i - 1].isspace()]


def head_and_tail_cuts(ends: list[int], starts: list[int], length: int) -> list[tuple[int, int]]:
    """Growing (head end, tail start) pairs, one unit on each side in turn, never overlapping."""

    def head_end(h: int) -> int:
        return ends[h - 1] if h else 0

    def tail_start(t: int) -> int:
        return starts[len(starts) - t] if t else length

    h = t = 0
    head_turn = True
    out: list[tuple[int, int]] = []
    while True:
        can_head = h < len(ends) and ends[h] <= tail_start(t)
        can_tail = t < len(starts) and starts[len(starts) - 1 - t] >= head_end(h)
        take_head = can_head and (head_turn or not can_tail)
        if take_head:
            h += 1
        elif can_tail:
            t += 1
        else:
            return out
        head_turn = not take_head
        out.append((head_end(h), tail_start(t)))


def truncate_head_tail(
    text: str, target: int, count: Count, known: int | None = None
) -> tuple[str, int, int, int]:
    """Like truncate_text, keeping the start and the end with the note in the middle."""
    total = len(text)
    tokens = count(text) if known is None else known
    if tokens <= target:
        return text, tokens, total, total

    def fits(cut: tuple[int, int]) -> tuple[str, int, int] | None:
        head = text[: cut[0]].rstrip()
        tail = text[cut[1] :]
        kept = len(head) + len(tail)
        if tail:
            sep = "\n" if "\n" in text[cut[0] : cut[1]] else " "
            note = f"[truncated: {total - kept} of {total} chars omitted]"
            candidate = f"{head}{sep}{note}{sep}{tail}"
        else:
            candidate = head + text_marker(total - kept, total)
        n = count(candidate)
        return (candidate, n, kept) if n <= target else None

    every = list(range(1, len(text)))
    levels = (
        (sentence_ends(text), sentence_starts(text)),
        (word_ends(text), word_starts(text)),
        (every, every),
    )
    for ends, starts in levels:
        cuts = head_and_tail_cuts(ends, starts, len(text))
        found = gallop(len(cuts), lambda i, c=cuts: fits(c[i]))
        if found:
            best = found[1]
            return best[0], best[1], best[2], total
    return text_fallback(total, target, count)


# --- json -------------------------------------------------------------------------------


def build_array(items: list[Any], k: int, partial: Any, has_partial: bool) -> list[Any]:
    n = len(items)
    out = list(items[:k])
    kept = k + (1 if has_partial else 0)
    if has_partial:
        out.append(partial)
    if kept < n:
        out.append(f"[truncated: {n - kept} of {n} items omitted]")
    return out


def build_object(
    entries: list[tuple[str, Any]], key: str, k: int, partial: Any, has_partial: bool
) -> dict[str, Any]:
    n = len(entries)
    out = dict(entries[:k])
    kept = k + (1 if has_partial else 0)
    if has_partial:
        out[entries[k][0]] = partial
    if kept < n:
        out[key] = f"{n - kept} of {n} fields omitted"
    return out


class Fitter:
    def __init__(self, count: Count) -> None:
        self.count = count

    def cost(self, value: Any) -> int:
        return self.count(dumps(value))

    def fit(self, value: Any, budget: int) -> tuple[Any, int] | None:
        serialized = dumps(value)
        if len(serialized.encode()) <= budget or self.count(serialized) <= budget:
            sized = isinstance(value, list | dict)
            kept = len(cast(list[Any], value)) if sized else 1
            whole: tuple[Any, int] = (value, kept)
            return whole
        return self.fit_known_over(value, budget)

    def fit_known_over(self, value: Any, budget: int) -> tuple[Any, int] | None:
        if isinstance(value, list):
            items = cast(list[Any], value)
            return self.fit_sequence(
                len(items), budget, lambda k, p, h: build_array(items, k, p, h), lambda k: items[k]
            )
        if isinstance(value, dict):
            entries = list(cast(dict[str, Any], value).items())
            key = "_tailor_truncated" if "_truncated" in value else "_truncated"
            return self.fit_sequence(
                len(entries),
                budget,
                lambda k, p, h: build_object(entries, key, k, p, h),
                lambda k: entries[k][1],
            )
        if isinstance(value, str):
            s = value
            out = self.shrink(
                budget, max(budget - 1, 0), lambda sub: truncate_text(s, sub, self.count)[0]
            )
            return None if out is None else (out, 1)
        return None

    def fit_sequence(
        self,
        n: int,
        budget: int,
        build: Callable[[int, Any, bool], Any],
        element: Callable[[int], Any],
    ) -> tuple[Any, int] | None:
        def probe(k: int) -> tuple[Any, int] | None:
            candidate = build(k, None, False)
            cost = self.cost(candidate)
            return (candidate, cost) if cost <= budget else None

        found = gallop(n, probe)
        if found is None:
            return None
        k, (base, base_cost) = found
        if k < n:
            slack = max(budget - base_cost, 0)
            if slack >= MIN_PARTIAL_TOKENS:

                def attempt(sub: int) -> Any:
                    inner = self.fit(element(k), sub)
                    return None if inner is None else build(k, inner[0], True)

                partial = self.shrink(budget, max(slack - 1, 0), attempt)
                if partial is not None:
                    return partial, k + 1
        return base, k

    def shrink(self, budget: int, start: int, attempt: Callable[[int], Any]) -> Any:
        sub = start
        for _ in range(MAX_SHRINK_STEPS):
            candidate = attempt(sub)
            if candidate is None:
                return None
            cost = self.cost(candidate)
            if cost <= budget:
                return candidate
            overshoot = cost - budget
            if overshoot >= sub:
                return None
            sub -= overshoot
        return None


def truncate_scalar(
    text: str, value: Any, target: int, count: Count
) -> tuple[str, int, str, int, int]:
    fitted = Fitter(count).fit(value, target) if isinstance(value, str) else None
    content = text if fitted is None else dumps(fitted[0])
    kept = len(content)
    if isinstance(value, str):
        parsed = json.loads(content)
        kept = len(parsed) if isinstance(parsed, str) else kept
    total = len(value) if isinstance(value, str) else len(text)
    return content, count(content), "text", kept, total


def truncate_json(
    text: str, target: int, count: Count, known: int | None = None
) -> tuple[str, int, str, int, int] | None:
    try:
        value: Any = json.loads(text)
    except ValueError:
        return None
    if not isinstance(value, list | dict):
        return truncate_scalar(text, value, target, count)
    compact = dumps(value)
    compact_tokens = known if known is not None and compact == text else count(compact)
    if compact_tokens <= target:
        return compact, compact_tokens, "json_compacted", len(compact), len(text)
    fitter = Fitter(count)
    kind = "json_array" if isinstance(value, list) else "json_object"
    total = len(cast(list[Any], value))
    fitted = fitter.fit_known_over(value, target)
    if fitted is None:
        if isinstance(value, list):
            fitted = (build_array(cast(list[Any], value), 0, None, False), 0)
        else:
            entries = list(cast(dict[str, Any], value).items())
            key = "_tailor_truncated" if "_truncated" in value else "_truncated"
            fitted = (build_object(entries, key, 0, None, False), 0)
    content = dumps(fitted[0])
    return content, count(content), kind, fitted[1], total


# --- messages ---------------------------------------------------------------------------


def content_tokens(m: Msg, count: Count) -> int:
    c = m.get("content")
    if c is None:
        return 0
    return count(c) if isinstance(c, str) else count(dumps(c))


def message_tokens(m: Msg, count: Count, content: int | None = None) -> int:
    body = content_tokens(m, count) if content is None else content
    total = MESSAGE_OVERHEAD + count(m["role"]) + body
    if m.get("name") is not None:
        total += 1 + count(m["name"])
    if m.get("tool_call_id") is not None:
        total += count(m["tool_call_id"])
    if m.get("tool_calls") is not None:
        total += count(dumps(m["tool_calls"]))
    return total


def calls_tools(m: Msg) -> bool:
    calls = m.get("tool_calls")
    return calls is not None and not (isinstance(calls, list) and not calls)


@dataclass
class Slot:
    origin: int | list[tuple[int, str, int]]
    group: int
    message: Msg
    original_content: Any
    original_tokens: int
    original_content_tokens: int
    tokens: int
    content_tokens: int
    pinned: bool


def even_targets(sizes: list[int], excess: int, floor: int) -> list[int]:
    shrinkable = sum(s for s in sizes if s > floor)
    if shrinkable == 0:
        return list(sizes)
    keep = max(shrinkable - excess, 0)
    return [size if size <= floor else max(size * keep // shrinkable, floor) for size in sizes]


@dataclass
class Policy:
    pin_system: bool = True
    pin_last_user: bool = True
    pin: list[int] = field(default_factory=list[int])
    keep_first_n: int = 0
    keep_last_n: int = 0
    tool_result_max_tokens: int | None = None
    min_tool_result_tokens: int = 32
    text_mode: str = "head"
    summary_max_tokens: int = 256
    summary_role: str = "system"
    strategies: list[str] = field(
        default_factory=lambda: ["truncate_tool_results", "summarize", "drop_oldest"]
    )


def fit(
    messages: list[Msg],
    budget: int,
    policy: Policy,
    count: Count,
    summarize: Callable[[list[Msg], int], str] | None = None,
) -> tuple[list[Msg], dict[str, Any]]:
    """Same contract as the Rust `fit`. Returns (messages, report)."""
    msgs = [{k: v for k, v in m.items() if k != "pinned"} for m in messages]
    flags = [bool(m.get("pinned", False)) for m in messages]
    last_user = max((i for i, m in enumerate(msgs) if m["role"] == "user"), default=None)
    group_of: list[int] = []
    g = -1
    i = 0
    while i < len(msgs):
        g += 1
        group_of.append(g)
        start = i
        i += 1
        if calls_tools(msgs[start]):
            while i < len(msgs) and msgs[i]["role"] == "tool":
                group_of.append(g)
                i += 1
    conversation = [i for i, m in enumerate(msgs) if m["role"] not in ("system", "developer")]
    tail = conversation[max(len(conversation) - policy.keep_last_n, 0) :]
    kept_groups = {group_of[i] for i in [*conversation[: policy.keep_first_n], *tail]}
    slots: list[Slot] = []
    for idx, m in enumerate(msgs):
        pinned = (
            flags[idx]
            or (policy.pin_system and m["role"] in ("system", "developer"))
            or (policy.pin_last_user and idx == last_user)
            or idx in policy.pin
            or group_of[idx] in kept_groups
        )
        ct = content_tokens(m, count)
        t = message_tokens(m, count, ct)
        slots.append(Slot(idx, group_of[idx], m, m.get("content"), t, ct, t, ct, pinned))
    state = {"total": REPLY_OVERHEAD + sum(s.tokens for s in slots), "next_group": g + 1}
    tokens_before = state["total"]
    truncations: dict[int, dict[str, Any]] = {}
    changes: list[dict[str, Any]] = []

    def excess() -> int:
        return max(state["total"] - budget, 0)

    def cuttable(s: Slot) -> bool:
        return not s.pinned and s.message["role"] == "tool" and isinstance(s.original_content, str)

    def cut(s: Slot, target: int, reason: str) -> None:
        text: str = s.original_content
        known = s.original_content_tokens
        j = truncate_json(text, target, count, known)
        if j is not None:
            content, tokens, kind, kept, total = j
        else:
            cut_text = truncate_head_tail if policy.text_mode == "head_tail" else truncate_text
            content, tokens, kept, total = cut_text(text, target, count, known)
            kind = "text"
        if tokens >= s.content_tokens:
            return
        s.message = {**s.message, "content": content}
        s.content_tokens = tokens
        new = message_tokens(s.message, count, tokens)
        state["total"] += new - s.tokens
        s.tokens = new
        if isinstance(s.origin, int):
            unit = {"json_array": "items", "json_object": "fields"}.get(kind, "chars")
            truncations[s.origin] = {
                "action": "truncated", "index": s.origin, "role": s.message["role"],
                "kind": kind, "kept": kept, "total": total, "unit": unit,
                "tokens_before": s.original_tokens, "tokens_after": new, "reason": reason,
            }  # fmt: skip

    def group_order() -> list[tuple[int, bool]]:
        out: list[tuple[int, bool]] = []
        for s in slots:
            if out and out[-1][0] == s.group:
                out[-1] = (s.group, out[-1][1] and not s.pinned)
            else:
                out.append((s.group, not s.pinned))
        return out

    def covered(s: Slot) -> list[tuple[int, str, int]]:
        if isinstance(s.origin, int):
            return [(s.origin, s.message["role"], s.original_tokens)]
        return s.origin

    if policy.tool_result_max_tokens is not None:
        cap = policy.tool_result_max_tokens
        for s in slots:
            if cuttable(s) and s.content_tokens > cap:
                cut(s, cap, f"tool result over the {cap}-token cap")

    for strategy in policy.strategies:
        if state["total"] <= budget:
            break
        if strategy == "truncate_tool_results":
            for s in slots:
                if state["total"] <= budget:
                    break
                if not cuttable(s):
                    continue
                current = s.content_tokens
                target = max(current - excess(), policy.min_tool_result_tokens)
                if target < current:
                    reason = f"over budget by {excess()} tokens; oldest tool results are cut first"
                    cut(s, target, reason)
        elif strategy == "truncate_tool_results_evenly":
            floor = policy.min_tool_result_tokens
            for _ in range(8):
                over, before = excess(), state["total"]
                pieces = [s for s in slots if cuttable(s)]
                reason = (
                    f"over budget by {over} tokens; the cut is shared across tool results by size"
                )
                for s, target in zip(
                    pieces,
                    even_targets([s.content_tokens for s in pieces], over, floor),
                    strict=True,
                ):
                    cut(s, target, reason)
                if state["total"] <= budget or state["total"] >= before:
                    break
        elif strategy == "summarize" and summarize is not None:
            limit = policy.summary_max_tokens
            role = policy.summary_role
            summary_cost = message_tokens({"role": role, "content": ""}, count) + limit
            needed = excess() + summary_cost
            chosen: list[int] = []
            freed = 0
            order = group_order()
            while order and not order[0][1]:
                order.pop(0)
            for grp, removable in order:
                if not removable or freed >= needed:
                    break
                freed += sum(s.tokens for s in slots if s.group == grp)
                chosen.append(grp)
            if freed <= summary_cost:
                continue
            taken = [s for s in slots if s.group in chosen]
            text = summarize([s.message for s in taken], limit)
            text = truncate_text(text, limit, count)[0]
            message = {"role": role, "content": text}
            st = content_tokens(message, count)
            tokens = message_tokens(message, count, st)
            if tokens >= freed:
                continue
            cov = [c for s in taken for c in covered(s)]
            indices = [c[0] for c in cov]
            reason = f"over budget by {excess()} tokens; oldest unpinned messages summarised"
            position = next(n for n, s in enumerate(slots) if s.group in chosen)
            slots[:] = [s for s in slots if s.group not in chosen]
            for idx in indices:
                truncations.pop(idx, None)
            slot = Slot(cov, state["next_group"], message, text, tokens, st, tokens, st, False)
            slots.insert(position, slot)
            state["next_group"] += 1
            state["total"] += tokens - freed
            changes.append({
                "action": "summarized", "indices": indices,
                "tokens_before": sum(c[2] for c in cov), "tokens_after": tokens, "reason": reason,
            })  # fmt: skip
        elif strategy == "drop_oldest":
            for grp, removable in group_order():
                if state["total"] <= budget:
                    break
                if not removable:
                    continue
                reason = (
                    f"over budget by {excess()} tokens; oldest unpinned messages are dropped first"
                )
                gone = [s for s in slots if s.group == grp]
                slots[:] = [s for s in slots if s.group != grp]
                first: int | None = None
                for s in gone:
                    state["total"] -= s.tokens
                    if not isinstance(s.origin, int):
                        idxs = [c[0] for c in s.origin]
                        changes[:] = [
                            c for c in changes
                            if not (c["action"] == "summarized" and c["indices"] == idxs)
                        ]  # fmt: skip
                    for idx, role, tok in covered(s):
                        truncations.pop(idx, None)
                        why = (
                            reason
                            if first is None
                            else (f"dropped together with message {first}, which calls it")
                        )
                        if isinstance(s.origin, int) and first is None:
                            first = idx
                        changes.append({
                            "action": "dropped", "index": idx, "role": role,
                            "tokens": tok, "reason": why,
                        })  # fmt: skip

    if state["total"] > budget:
        raise Unreachable(f"budget of {budget} tokens is unreachable: reached {state['total']}")
    all_changes = [truncations[k] for k in sorted(truncations)] + changes

    def first_index(c: dict[str, Any]) -> int:
        return c["indices"][0] if c["action"] == "summarized" else c["index"]

    all_changes.sort(key=first_index)
    report = {
        "budget": budget, "counter": "", "tokens_before": tokens_before,
        "tokens_after": state["total"], "messages_before": len(msgs),
        "messages_after": len(slots), "changes": all_changes,
    }  # fmt: skip
    return [s.message for s in slots], report
