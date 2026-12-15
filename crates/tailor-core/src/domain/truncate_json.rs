//! Structural JSON truncation: arrays lose whole elements, objects lose whole fields,
//! and a note with the true total takes their place. The output always parses.

use serde_json::{Map, Value};

use super::Truncation;
use super::report::TruncationKind;
use super::search::gallop;
use super::truncate_text::truncate_text;
use crate::ports::TokenCounter;

/// Below this many spare tokens, the element at the cut is not partially kept.
const MIN_PARTIAL_TOKENS: usize = 8;
/// Retries when a partially kept element overshoots by a few tokens.
const MAX_SHRINK_STEPS: usize = 8;

/// Cuts `text` to at most `target` tokens if it is JSON, keeping it valid JSON.
/// Returns `None` when `text` is not JSON.
///
/// Arrays and objects are cut structurally; a JSON string is cut inside its quotes;
/// numbers, booleans and null are kept whole. Returns `Some` with `tokens > target` when
/// nothing valid fits; callers then drop the message instead.
pub fn truncate_json(text: &str, target: usize, counter: &dyn TokenCounter) -> Option<Truncation> {
    truncate_json_counted(text, None, target, counter)
}

/// [`truncate_json`] when the caller already knows how many tokens `text` has.
pub fn truncate_json_counted(
    text: &str,
    known: Option<usize>,
    target: usize,
    counter: &dyn TokenCounter,
) -> Option<Truncation> {
    let value: Value = serde_json::from_str(text).ok()?;
    if !(value.is_array() || value.is_object()) {
        return Some(truncate_scalar(text, &value, target, counter));
    }
    let compact = value.to_string();
    let compact_fits = match known {
        Some(tokens) if compact == text => (tokens <= target).then_some(tokens),
        _ => counter.count_within(&compact, target),
    };
    if let Some(compact_tokens) = compact_fits {
        return Some(Truncation {
            kept: compact.chars().count(),
            total: text.chars().count(),
            content: compact,
            tokens: compact_tokens,
            kind: TruncationKind::JsonCompacted,
        });
    }
    let fitter = Fitter { counter };
    let (kind, total) = match &value {
        Value::Array(items) => (TruncationKind::JsonArray, items.len()),
        Value::Object(map) => (TruncationKind::JsonObject, map.len()),
        _ => unreachable!("checked above"),
    };
    let fitted = fitter.fit_known_over(&value, target).unwrap_or_else(|| fitter.minimal(&value));
    let content = fitted.value.to_string();
    Some(Truncation { tokens: counter.count(&content), content, kind, kept: fitted.kept, total })
}

fn truncate_scalar(text: &str, value: &Value, target: usize, counter: &dyn TokenCounter) -> Truncation {
    let total = value.as_str().unwrap_or(text).chars().count();
    let fitted = match value {
        Value::String(s) => Fitter { counter }.fit_string(s, target).map(|f| f.value),
        _ => None,
    };
    let content = fitted.map_or_else(|| text.to_owned(), |v| v.to_string());
    let kept = match serde_json::from_str::<Value>(&content) {
        Ok(Value::String(s)) if value.is_string() => s.chars().count(),
        _ => content.chars().count(),
    };
    Truncation { tokens: counter.count(&content), content, kind: TruncationKind::Text, kept, total }
}

/// The note placed in a cut array.
pub fn array_marker(omitted: usize, total: usize) -> Value {
    Value::String(format!("[truncated: {omitted} of {total} items omitted]"))
}

/// The note placed in a cut object, under [`object_marker_key`].
pub fn object_marker(omitted: usize, total: usize) -> Value {
    Value::String(format!("{omitted} of {total} fields omitted"))
}

/// `_truncated`, or `_tailor_truncated` when the object already has `_truncated`.
pub fn object_marker_key(map: &Map<String, Value>) -> &'static str {
    if map.contains_key("_truncated") { "_tailor_truncated" } else { "_truncated" }
}

struct Fitted {
    value: Value,
    kept: usize,
}

struct Fitter<'a> {
    counter: &'a dyn TokenCounter,
}

impl Fitter<'_> {
    fn cost(&self, value: &Value) -> usize {
        self.counter.count(&value.to_string())
    }

    /// The largest prefix of `value` that fits in `budget`, or `None` if nothing does.
    fn fit(&self, value: &Value, budget: usize) -> Option<Fitted> {
        // Every token is at least one byte, so short values fit without counting.
        let serialized = value.to_string();
        if serialized.len() <= budget || self.counter.count_within(&serialized, budget).is_some() {
            let kept = match value {
                Value::Array(a) => a.len(),
                Value::Object(o) => o.len(),
                _ => 1,
            };
            return Some(Fitted { value: value.clone(), kept });
        }
        self.fit_known_over(value, budget)
    }

    /// Like [`Self::fit`], for a value already known not to fit whole.
    fn fit_known_over(&self, value: &Value, budget: usize) -> Option<Fitted> {
        match value {
            Value::Array(items) => {
                self.fit_sequence(items.len(), budget, |k, partial| build_array(items, k, partial), |k| &items[k])
            }
            Value::Object(map) => {
                let entries: Vec<(&String, &Value)> = map.iter().collect();
                let key = object_marker_key(map);
                self.fit_sequence(
                    entries.len(),
                    budget,
                    |k, partial| build_object(&entries, key, k, partial),
                    |k| entries[k].1,
                )
            }
            Value::String(s) => self.fit_string(s, budget),
            _ => None,
        }
    }

    /// Empty container with its note: the smallest valid stand-in.
    fn minimal(&self, value: &Value) -> Fitted {
        let value = match value {
            Value::Array(items) => build_array(items, 0, None),
            Value::Object(map) => {
                let entries: Vec<(&String, &Value)> = map.iter().collect();
                build_object(&entries, object_marker_key(map), 0, None)
            }
            other => other.clone(),
        };
        Fitted { value, kept: 0 }
    }

    fn fit_string(&self, s: &str, budget: usize) -> Option<Fitted> {
        self.shrink(budget, budget.saturating_sub(1), |sub| {
            Some(Value::String(truncate_text(s, sub, self.counter).content))
        })
        .map(|value| Fitted { value, kept: 1 })
    }

    /// Keeps the longest prefix of `n` elements that fits, then tries to keep a cut-down
    /// copy of the next element in the space left.
    fn fit_sequence<'v>(
        &self,
        n: usize,
        budget: usize,
        build: impl Fn(usize, Option<Value>) -> Value,
        element: impl Fn(usize) -> &'v Value,
    ) -> Option<Fitted> {
        let (k, (base, base_cost)) = gallop(n, |k| {
            let candidate = build(k, None);
            let cost = self.counter.count_within(&candidate.to_string(), budget)?;
            Some((candidate, cost))
        })?;
        if k < n {
            let slack = budget.saturating_sub(base_cost);
            if slack >= MIN_PARTIAL_TOKENS {
                let partial = self.shrink(budget, slack.saturating_sub(1), |sub| {
                    let inner = self.fit(element(k), sub)?;
                    Some(build(k, Some(inner.value)))
                });
                if let Some(value) = partial {
                    return Some(Fitted { value, kept: k + 1 });
                }
            }
        }
        Some(Fitted { value: base, kept: k })
    }

    /// Calls `attempt` with a shrinking inner budget until its result fits `budget`.
    fn shrink(&self, budget: usize, start: usize, attempt: impl Fn(usize) -> Option<Value>) -> Option<Value> {
        let mut sub = start;
        for _ in 0..MAX_SHRINK_STEPS {
            let candidate = attempt(sub)?;
            let cost = self.cost(&candidate);
            if cost <= budget {
                return Some(candidate);
            }
            let overshoot = cost - budget;
            if overshoot >= sub {
                return None;
            }
            sub -= overshoot;
        }
        None
    }
}

fn build_array(items: &[Value], k: usize, partial: Option<Value>) -> Value {
    let n = items.len();
    let mut out: Vec<Value> = items[..k].to_vec();
    let kept = k + usize::from(partial.is_some());
    out.extend(partial);
    if kept < n {
        out.push(array_marker(n - kept, n));
    }
    Value::Array(out)
}

fn build_object(entries: &[(&String, &Value)], key: &str, k: usize, partial: Option<Value>) -> Value {
    let n = entries.len();
    let mut out = Map::new();
    for (name, value) in &entries[..k] {
        out.insert((*name).clone(), (*value).clone());
    }
    let kept = k + usize::from(partial.is_some());
    if let Some(value) = partial {
        out.insert(entries[k].0.clone(), value);
    }
    if kept < n {
        out.insert(key.to_owned(), object_marker(n - kept, n));
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::CharEstimate;
    use serde_json::json;

    fn cut(value: &Value, target: usize) -> (Value, Truncation) {
        let t = truncate_json(&value.to_string(), target, &CharEstimate).expect("json");
        (serde_json::from_str(&t.content).expect("parses"), t)
    }

    #[test]
    fn non_json_is_not_handled() {
        assert!(truncate_json("hello", 5, &CharEstimate).is_none());
        assert!(truncate_json("{\"a\": 1", 1, &CharEstimate).is_none());
    }

    #[test]
    fn json_strings_are_cut_inside_their_quotes() {
        let text = Value::String("A sentence. ".repeat(50)).to_string();
        let t = truncate_json(&text, 20, &CharEstimate).unwrap();
        let out: Value = serde_json::from_str(&t.content).expect("still a JSON string");
        assert!(out.as_str().unwrap().ends_with("chars omitted]"));
        assert!(t.tokens <= 20);
    }

    #[test]
    fn large_numbers_keep_their_exact_digits() {
        let text = r#"[123456789012345678901234567890, 0.1000000000000000055511151231257827, 1e400]"#;
        let t = truncate_json(text, 100, &CharEstimate).unwrap();
        assert_eq!(t.content, "[123456789012345678901234567890,0.1000000000000000055511151231257827,1e+400]");
    }

    #[test]
    fn numbers_are_kept_whole() {
        let t = truncate_json("123456789012345678901234567890", 2, &CharEstimate).unwrap();
        assert_eq!(t.content, "123456789012345678901234567890");
        assert!(t.tokens > 2);
    }

    #[test]
    fn pretty_json_that_fits_compacted_is_compacted() {
        let pretty = serde_json::to_string_pretty(&json!({"a": [1, 2, 3], "b": "x"})).unwrap();
        let t = truncate_json(&pretty, 8, &CharEstimate).unwrap();
        assert_eq!(t.kind, TruncationKind::JsonCompacted);
        assert_eq!(t.content, r#"{"a":[1,2,3],"b":"x"}"#);
    }

    #[test]
    fn arrays_are_cut_by_whole_elements_with_true_total() {
        let rows: Vec<Value> = (0..50).map(|i| json!({"id": i, "name": format!("row {i}")})).collect();
        let (out, t) = cut(&Value::Array(rows.clone()), 60);
        let arr = out.as_array().unwrap();
        assert_eq!(t.kind, TruncationKind::JsonArray);
        assert_eq!(t.total, 50);
        let last = arr.last().unwrap().as_str().unwrap();
        assert!(last.ends_with("of 50 items omitted]"), "{last}");
        for (i, row) in arr[..arr.len() - 1].iter().enumerate() {
            assert_eq!(row, &rows[i], "kept elements are unchanged");
        }
        assert!(t.tokens <= 60);
    }

    #[test]
    fn objects_are_cut_by_whole_fields() {
        let mut map = Map::new();
        for i in 0..20 {
            map.insert(format!("field_{i}"), json!(i * 1000));
        }
        let (out, t) = cut(&Value::Object(map), 40);
        let obj = out.as_object().unwrap();
        assert_eq!(t.kind, TruncationKind::JsonObject);
        assert!(obj["_truncated"].as_str().unwrap().ends_with("of 20 fields omitted"));
        assert_eq!(obj["field_0"], json!(0));
    }

    #[test]
    fn single_huge_element_is_cut_inside() {
        let big = json!([{"title": "x", "rows": (0..200).collect::<Vec<_>>()}]);
        let (out, t) = cut(&big, 50);
        assert_eq!(t.kept, 1, "the one element is partially kept");
        let rows = out[0]["rows"].as_array().unwrap();
        assert!(rows.last().unwrap().as_str().unwrap().contains("of 200 items omitted"));
    }

    #[test]
    fn existing_truncated_key_is_not_overwritten() {
        let mut map = Map::new();
        map.insert("_truncated".into(), json!(false));
        for i in 0..30 {
            map.insert(format!("k{i}"), json!("vvvvvvvvvvvvvvvv"));
        }
        let (out, _) = cut(&Value::Object(map), 30);
        assert_eq!(out["_truncated"], json!(false));
        assert!(out["_tailor_truncated"].is_string());
    }

    #[test]
    fn impossible_target_returns_minimal_container() {
        let t = truncate_json(&json!([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).to_string(), 1, &CharEstimate).unwrap();
        let out: Value = serde_json::from_str(&t.content).unwrap();
        assert_eq!(out, json!(["[truncated: 10 of 10 items omitted]"]));
        assert_eq!(t.kept, 0);
    }
}
