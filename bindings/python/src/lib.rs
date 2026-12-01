//! Native module behind the `llm_context_fit` Python package.
//! The Python layer validates with Pydantic and calls `fit_json`.

use std::cell::RefCell;

use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use tailor_core::{FitError, Message, Summarizer};

create_exception!(_native, TailorError, PyException, "Base class for every error raised by fit.");
create_exception!(
    _native,
    BudgetUnreachableError,
    TailorError,
    "The policy cannot bring the conversation under budget."
);
create_exception!(_native, InvalidPolicyError, TailorError, "The policy is invalid for this conversation.");
create_exception!(_native, InvalidInputError, TailorError, "The messages are not valid chat messages.");
create_exception!(_native, UnknownCounterError, TailorError, "The token counter name is not known.");
create_exception!(_native, SummarizerError, TailorError, "The summariser callback failed.");

/// Calls a Python callable `(messages_json: str, max_tokens: int) -> str`.
/// A Python exception is kept so it can be re-raised as the cause.
struct PySummarizer<'py> {
    callback: Bound<'py, PyAny>,
    raised: RefCell<Option<PyErr>>,
}

impl Summarizer for PySummarizer<'_> {
    fn summarize(&self, messages: &[Message], max_tokens: usize) -> Result<String, String> {
        let json = serde_json_string(messages);
        let result = self.callback.call1((json, max_tokens)).and_then(|r| r.extract::<String>());
        result.map_err(|err| {
            let text = err.to_string();
            *self.raised.borrow_mut() = Some(err);
            text
        })
    }
}

fn serde_json_string(messages: &[Message]) -> String {
    tailor_core::domain::message::to_json(messages)
}

fn to_py_err(py: Python<'_>, err: FitError, cause: Option<PyErr>) -> PyErr {
    let text = err.to_string();
    let py_err = match err {
        FitError::BudgetUnreachable { .. } => BudgetUnreachableError::new_err(text),
        FitError::InvalidPolicy(_) => InvalidPolicyError::new_err(text),
        FitError::InvalidInput(_) => InvalidInputError::new_err(text),
        FitError::UnknownCounter(_) => UnknownCounterError::new_err(text),
        FitError::SummarizerFailed(_) => SummarizerError::new_err(text),
    };
    py_err.set_cause(py, cause);
    py_err
}

/// Fits a JSON list of messages into `budget` tokens. Returns `(messages_json, report_json)`.
#[pyfunction]
#[pyo3(signature = (messages_json, budget, policy_json=None, counter="o200k", summarize=None))]
fn fit_json(
    py: Python<'_>,
    messages_json: &str,
    budget: usize,
    policy_json: Option<&str>,
    counter: &str,
    summarize: Option<Bound<'_, PyAny>>,
) -> PyResult<(String, String)> {
    match summarize {
        None => py
            .detach(|| tailor_core::fit_json(messages_json, budget, policy_json, counter, None))
            .map_err(|e| to_py_err(py, e, None)),
        Some(callback) => {
            let summarizer = PySummarizer { callback, raised: RefCell::new(None) };
            tailor_core::fit_json(messages_json, budget, policy_json, counter, Some(&summarizer))
                .map_err(|e| to_py_err(py, e, summarizer.raised.take()))
        }
    }
}

/// Counts tokens in `text` with the named counter.
#[pyfunction]
#[pyo3(signature = (text, counter="o200k"))]
fn count_tokens(py: Python<'_>, text: &str, counter: &str) -> PyResult<usize> {
    let counter = tailor_core::counter_by_name(counter).map_err(|e| to_py_err(py, e, None))?;
    Ok(py.detach(|| counter.count(text)))
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(fit_json, m)?)?;
    m.add_function(wrap_pyfunction!(count_tokens, m)?)?;
    let py = m.py();
    m.add("TailorError", py.get_type::<TailorError>())?;
    m.add("BudgetUnreachableError", py.get_type::<BudgetUnreachableError>())?;
    m.add("InvalidPolicyError", py.get_type::<InvalidPolicyError>())?;
    m.add("InvalidInputError", py.get_type::<InvalidInputError>())?;
    m.add("UnknownCounterError", py.get_type::<UnknownCounterError>())?;
    m.add("SummarizerError", py.get_type::<SummarizerError>())?;
    Ok(())
}
