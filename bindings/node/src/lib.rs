//! Native addon behind the `llm-context-fit` npm package.
//! The TypeScript layer validates with Zod and calls `fitJson`.

use std::cell::RefCell;

use napi::bindgen_prelude::{FnArgs, Function};
use napi::{Error, Result};
use napi_derive::napi;
use tailor_core::{FitError, Message, Summarizer, TokenCounter};

/// Fitted messages and report, both as JSON.
#[napi(object)]
pub struct FitJsonResult {
    pub messages: String,
    pub report: String,
}

struct JsSummarizer<'a> {
    callback: Function<'a, FnArgs<(String, u32)>, String>,
    raised: RefCell<Option<Error>>,
}

impl Summarizer for JsSummarizer<'_> {
    fn summarize(&self, messages: &[Message], max_tokens: usize) -> std::result::Result<String, String> {
        let json = tailor_core::domain::message::to_json(messages);
        let max = u32::try_from(max_tokens).unwrap_or(u32::MAX);
        self.callback.call((json, max).into()).map_err(|err| {
            let text = err.reason.clone();
            *self.raised.borrow_mut() = Some(err);
            text
        })
    }
}

/// Calls a JavaScript function `(text: string) => number`. The first error is kept, later
/// calls return 0, and `fit_json` reports it once the fit returns.
struct JsCounter<'a> {
    callback: Function<'a, String, u32>,
    raised: RefCell<Option<Error>>,
}

impl TokenCounter for JsCounter<'_> {
    fn count(&self, text: &str) -> usize {
        if self.raised.borrow().is_some() {
            return 0;
        }
        match self.callback.call(text.to_owned()) {
            Ok(tokens) => tokens as usize,
            Err(err) => {
                *self.raised.borrow_mut() = Some(err);
                0
            }
        }
    }

    fn name(&self) -> &str {
        "custom"
    }
}

/// The error's `code` is the stable kind (`budget_unreachable`, ...), shared with Python.
fn to_js_error(err: FitError) -> Error {
    Error::new(napi::Status::GenericFailure, format!("{}: {err}", err.kind()))
}

/// Fits a JSON array of messages into `budget` tokens. `count`, when given, replaces the
/// named `counter`.
#[napi]
pub fn fit_json(
    messages_json: String,
    budget: u32,
    policy_json: Option<String>,
    counter: String,
    summarize: Option<Function<FnArgs<(String, u32)>, String>>,
    count: Option<Function<String, u32>>,
) -> Result<FitJsonResult> {
    let summarizer = summarize.map(|callback| JsSummarizer { callback, raised: RefCell::new(None) });
    let as_summarizer = summarizer.as_ref().map(|s| s as &dyn Summarizer);
    let policy = policy_json.as_deref();
    let result = match count {
        None => tailor_core::fit_json(&messages_json, budget as usize, policy, &counter, as_summarizer),
        Some(callback) => {
            let custom = JsCounter { callback, raised: RefCell::new(None) };
            let result =
                tailor_core::fit_json_with_counter(&messages_json, budget as usize, policy, &custom, as_summarizer);
            if let Some(raised) = custom.raised.take() {
                return Err(to_js_error(FitError::CounterFailed(raised.reason)));
            }
            result
        }
    };
    match result {
        Ok((messages, report)) => Ok(FitJsonResult { messages, report }),
        Err(err) => {
            if let (FitError::SummarizerFailed(_), Some(raised)) = (&err, summarizer.and_then(|s| s.raised.take())) {
                return Err(Error::new(napi::Status::GenericFailure, format!("summarizer_failed: {}", raised.reason)));
            }
            Err(to_js_error(err))
        }
    }
}

/// Counts tokens in `text` with the named counter.
#[napi]
pub fn count_tokens(text: String, counter: String) -> Result<u32> {
    let counter = tailor_core::counter_by_name(&counter).map_err(to_js_error)?;
    Ok(u32::try_from(counter.count(&text)).unwrap_or(u32::MAX))
}
