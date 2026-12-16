//! End-to-end: run the `tailor` binary on the recorded example session.

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn example() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/agent-session.json")
}

fn tailor(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_tailor")).args(args).output().expect("binary runs")
}

#[cfg(feature = "o200k")]
#[test]
fn fits_the_example_and_prints_a_readable_report() {
    let out = tailor(&[example().to_str().unwrap(), "--budget", "4000", "--counter", "o200k"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("budget 4,000 tokens, counted with o200k"));
    assert!(text.contains("truncated"));
    assert!(text.contains("json_array: kept"));
    assert!(!text.contains('\x1b'), "no colour when not a terminal");
}

#[test]
fn writes_fitted_messages_and_a_json_report() {
    let dir = std::env::temp_dir().join(format!("tailor-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fitted = dir.join("fitted.json");
    let out = tailor(&[example().to_str().unwrap(), "-b", "3000", "--json", "--out", fitted.to_str().unwrap()]);
    assert!(out.status.success());
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(report["tokens_after"].as_u64().unwrap() <= 3000);
    let messages: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&fitted).unwrap()).unwrap();
    assert_eq!(messages.len() as u64, report["messages_after"].as_u64().unwrap());
    let input: Value = serde_json::from_str(&std::fs::read_to_string(example()).unwrap()).unwrap();
    for m in messages.iter().filter(|m| m["role"] == "tool") {
        let original =
            input["messages"].as_array().unwrap().iter().find(|o| o["tool_call_id"] == m["tool_call_id"]).unwrap();
        if serde_json::from_str::<Value>(original["content"].as_str().unwrap()).is_ok() {
            serde_json::from_str::<Value>(m["content"].as_str().unwrap()).expect("cut JSON parses");
        }
    }
}

#[test]
fn reads_stdin_and_reports_errors() {
    let out = tailor(&[example().to_str().unwrap(), "-b", "5"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unreachable"));
    let out = tailor(&["missing.json", "-b", "5"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing.json"));
    let out = tailor(&[example().to_str().unwrap(), "-b", "5", "--counter", "gpt2"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown token counter"));
}

#[test]
fn default_counter_is_o200k_when_built_in_and_chars_otherwise() {
    let out = tailor(&[example().to_str().unwrap(), "-b", "4000", "--json"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected = if cfg!(feature = "o200k") { "o200k" } else { "chars" };
    assert_eq!(report["counter"], expected);
}

#[cfg(not(feature = "cl100k"))]
#[test]
fn a_left_out_encoding_says_which_feature_adds_it() {
    let out = tailor(&[example().to_str().unwrap(), "-b", "4000", "--counter", "cl100k"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("not in this build") && err.contains("`cl100k` feature"), "{err}");
}
