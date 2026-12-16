//! `tailor`: fit a recorded conversation into a token budget and print the report.

mod view;

use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use serde_json::Value;
use tailor_core::{Message, Policy, counter_by_name, fit};

/// Exact o200k counts when the build has them, the character estimate otherwise.
const DEFAULT_COUNTER: &str = if cfg!(feature = "o200k") { "o200k" } else { "chars" };

/// Fit a conversation into a token budget without breaking it.
#[derive(Debug, Parser)]
#[command(name = "tailor", version, about)]
struct Args {
    /// Conversation file: a JSON array of messages, or an object with a `messages` array.
    /// Use `-` for standard input.
    file: PathBuf,
    /// Token budget for the whole conversation.
    #[arg(short, long)]
    budget: usize,
    /// Token counter: o200k, cl100k or chars (encodings left out of this build are refused).
    #[arg(short, long, default_value = DEFAULT_COUNTER)]
    counter: String,
    /// Policy file (JSON). Missing fields take their defaults.
    #[arg(short, long)]
    policy: Option<PathBuf>,
    /// Write the fitted messages here as JSON.
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// Print the report as JSON instead of a table.
    #[arg(long)]
    json: bool,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("tailor: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    let messages = read_messages(&args.file)?;
    let policy = match &args.policy {
        Some(path) => serde_json::from_str::<Policy>(&read(path)?).map_err(|e| format!("policy: {e}"))?,
        None => Policy::default(),
    };
    let counter = counter_by_name(&args.counter).map_err(|e| e.to_string())?;
    let outcome = fit(messages, args.budget, &policy, counter.as_ref(), None).map_err(|e| e.to_string())?;
    if let Some(path) = &args.out {
        let text = serde_json::to_string_pretty(&outcome.messages).map_err(|e| e.to_string())?;
        std::fs::write(path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if args.json {
        println!("{}", serde_json::to_string_pretty(&outcome.report).map_err(|e| e.to_string())?);
    } else {
        print!("{}", view::render(&outcome.report, std::io::stdout().is_terminal()));
    }
    Ok(())
}

fn read(path: &PathBuf) -> Result<String, String> {
    if path.as_os_str() == "-" {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).map_err(|e| format!("stdin: {e}"))?;
        return Ok(text);
    }
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_messages(path: &PathBuf) -> Result<Vec<Message>, String> {
    let value: Value = serde_json::from_str(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    let list = match value {
        Value::Object(mut body) => body.remove("messages").ok_or("expected a `messages` array")?,
        other => other,
    };
    serde_json::from_value(list).map_err(|e| format!("messages: {e}"))
}
