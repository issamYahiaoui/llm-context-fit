//! Shared test vectors in `tests/vectors/`: the same files run through Rust, Python and Node.
//! `BLESS=1 cargo test --test vectors` rewrites the expected output from this implementation.
//! A vector whose counter is `len` uses a caller-supplied counter that returns the number of
//! characters; each binding passes its own callable for it. A build without an encoding
//! (see the `o200k` and `cl100k` features) skips the vectors counted with it.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use tailor_core::adapters::COUNTER_NAMES;
use tailor_core::{Message, Summarizer, TokenCounter, fit_json, fit_json_with_counter};

struct Fixed(String);
impl Summarizer for Fixed {
    fn summarize(&self, _: &[Message], _: usize) -> Result<String, String> {
        Ok(self.0.clone())
    }
}

/// The Rust side of the `len` counter: one token per character.
struct CharLen;
impl TokenCounter for CharLen {
    fn count(&self, text: &str) -> usize {
        text.chars().count()
    }
    fn name(&self) -> &str {
        "custom"
    }
}

fn vector_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/vectors")
}

fn run(vector: &Value) -> Value {
    let summarizer = vector["summary"].as_str().map(|s| Fixed(s.to_owned()));
    let input = vector["input"].to_string();
    let budget = vector["budget"].as_u64().unwrap() as usize;
    let policy = vector["policy"].to_string();
    let summarizer = summarizer.as_ref().map(|s| s as &dyn Summarizer);
    let result = match vector["counter"].as_str().unwrap() {
        "len" => fit_json_with_counter(&input, budget, Some(&policy), &CharLen, summarizer),
        name => fit_json(&input, budget, Some(&policy), name, summarizer),
    };
    match result {
        Ok((messages, report)) => json!({
            "messages": serde_json::from_str::<Value>(&messages).unwrap(),
            "report": serde_json::from_str::<Value>(&report).unwrap(),
        }),
        Err(err) => json!({ "error": err.kind() }),
    }
}

#[test]
fn shared_vectors() {
    let bless = std::env::var_os("BLESS").is_some();
    let mut paths: Vec<PathBuf> = fs::read_dir(vector_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 10, "expected the shared vectors, found {}", paths.len());
    for path in paths {
        let mut vector: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let counter = vector["counter"].as_str().unwrap();
        if counter != "len" && !COUNTER_NAMES.contains(&counter) {
            assert!(!bless, "BLESS needs every counter; build with the default features");
            continue;
        }
        let actual = run(&vector);
        if bless {
            vector["expected"] = actual;
            fs::write(&path, serde_json::to_string_pretty(&vector).unwrap() + "\n").unwrap();
        } else {
            assert_eq!(actual, vector["expected"], "vector {}", path.display());
        }
    }
}
