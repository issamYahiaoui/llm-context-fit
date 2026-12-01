//! Times `fit` in Rust alone: `cargo run --release --example bench -- FILE BUDGET COUNTER WARMUP RUNS`.
//! Prints one JSON object with every measured run in microseconds. Used by `bench/run.py`.

use std::time::Instant;

use tailor_core::{Message, Policy, counter_by_name, fit};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, budget, counter, warmup, runs] = args.as_slice() else {
        eprintln!("usage: bench FILE BUDGET COUNTER WARMUP RUNS");
        std::process::exit(2);
    };
    let messages: Vec<Message> = serde_json::from_str(&std::fs::read_to_string(file).expect("read")).expect("parse");
    let budget: usize = budget.parse().expect("budget");
    let counter = counter_by_name(counter).expect("counter");
    let policy = Policy::default();
    let mut timings = Vec::new();
    for i in 0..warmup.parse::<usize>().expect("warmup") + runs.parse::<usize>().expect("runs") {
        let input = messages.clone();
        let start = Instant::now();
        let out = fit(input, budget, &policy, counter.as_ref(), None).expect("fits");
        let elapsed = start.elapsed().as_secs_f64() * 1e6;
        std::hint::black_box(out);
        if i >= warmup.parse::<usize>().unwrap() {
            timings.push(elapsed);
        }
    }
    println!("{}", serde_json::json!({ "unit": "us", "runs": timings }));
}
