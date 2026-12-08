//! Native module behind the `llm_context_fit` Python package.
//! The Python layer validates with Pydantic and calls `fit`. Messages cross as Python
//! objects, converted in `convert`, so no JSON text is written or parsed on the way.

mod convert;

use std::cell::RefCell;

use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use serde_json::Value;
use tailor_core::{FitError, Message, Summarizer, TokenCounter};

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
create_exception!(_native, CounterError, TailorError, "The token counter callback failed.");

/// Calls a Python callable `(messages: list[dict], max_tokens: int) -> str`.
/// A Python exception is kept so it can be re-raised as the cause.
struct PySummarizer<'py> {
    callback: Bound<'py, PyAny>,
    raised: RefCell<Option<PyErr>>,
}

impl Summarizer for PySummarizer<'_> {
    fn summarize(&self, messages: &[Message], max_tokens: usize) -> Result<String, String> {
        let py = self.callback.py();
        let value = tailor_core::domain::message::to_value(messages);
        let result = convert::to_python(py, &value)
            .and_then(|list| self.callback.call1((list, max_tokens)))
            .and_then(|r| r.extract::<String>());
        result.map_err(|err| {
            let text = err.to_string();
            *self.raised.borrow_mut() = Some(err);
            text
        })
    }
}

/// Calls a Python callable `(text: str) -> int`. The first exception is kept, later calls
/// return 0, and `fit` raises it once the fit returns.
struct PyCounter<'py> {
    callback: Bound<'py, PyAny>,
    raised: RefCell<Option<PyErr>>,
}

impl TokenCounter for PyCounter<'_> {
    fn count(&self, text: &str) -> usize {
        if self.raised.borrow().is_some() {
            return 0;
        }
        match self.callback.call1((text,)).and_then(|r| r.extract::<usize>()) {
            Ok(tokens) => tokens,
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

fn to_py_err(py: Python<'_>, err: FitError, cause: Option<PyErr>) -> PyErr {
    let text = err.to_string();
    let py_err = match err {
        FitError::BudgetUnreachable { .. } => BudgetUnreachableError::new_err(text),
        FitError::InvalidPolicy(_) => InvalidPolicyError::new_err(text),
        FitError::InvalidInput(_) => InvalidInputError::new_err(text),
        FitError::UnknownCounter(_) => UnknownCounterError::new_err(text),
        FitError::SummarizerFailed(_) => SummarizerError::new_err(text),
        FitError::CounterFailed(_) => CounterError::new_err(text),
    };
    py_err.set_cause(py, cause);
    py_err
}

/// Fits a list of message dicts into `budget` tokens. Returns `(messages, report_json)`.
/// `count`, when given, replaces the named `counter`.
#[pyfunction]
#[pyo3(signature = (messages, budget, policy_json=None, counter="o200k", summarize=None, count=None))]
fn fit<'py>(
    py: Python<'py>,
    messages: &Bound<'py, PyAny>,
    budget: usize,
    policy_json: Option<&str>,
    counter: &str,
    summarize: Option<Bound<'py, PyAny>>,
    count: Option<Bound<'py, PyAny>>,
) -> PyResult<(Bound<'py, PyAny>, String)> {
    let messages =
        convert::to_value(messages).map_err(|e| to_py_err(py, FitError::InvalidInput(e.to_string()), None))?;
    let (fitted, report) = fit_value(py, messages, budget, policy_json, counter, summarize, count)?;
    Ok((convert::to_python(py, &fitted)?, report))
}

/// Runs the fit. Without callbacks it runs with the interpreter released.
fn fit_value(
    py: Python<'_>,
    messages: Value,
    budget: usize,
    policy_json: Option<&str>,
    counter: &str,
    summarize: Option<Bound<'_, PyAny>>,
    count: Option<Bound<'_, PyAny>>,
) -> PyResult<(Value, String)> {
    if summarize.is_none() && count.is_none() {
        let named = tailor_core::counter_by_name(counter).map_err(|e| to_py_err(py, e, None))?;
        return py
            .detach(|| tailor_core::fit_value_with_counter(messages, budget, policy_json, named.as_ref(), None))
            .map_err(|e| to_py_err(py, e, None));
    }
    let summarizer = summarize.map(|callback| PySummarizer { callback, raised: RefCell::new(None) });
    let as_summarizer = summarizer.as_ref().map(|s| s as &dyn Summarizer);
    let result = match count {
        None => {
            let named = tailor_core::counter_by_name(counter).map_err(|e| to_py_err(py, e, None))?;
            tailor_core::fit_value_with_counter(messages, budget, policy_json, named.as_ref(), as_summarizer)
        }
        Some(callback) => {
            let custom = PyCounter { callback, raised: RefCell::new(None) };
            let result = tailor_core::fit_value_with_counter(messages, budget, policy_json, &custom, as_summarizer);
            if let Some(err) = custom.raised.take() {
                let failed = FitError::CounterFailed(err.to_string());
                return Err(to_py_err(py, failed, Some(err)));
            }
            result
        }
    };
    result.map_err(|e| to_py_err(py, e, summarizer.and_then(|s| s.raised.take())))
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
    m.add_function(wrap_pyfunction!(fit, m)?)?;
    m.add_function(wrap_pyfunction!(count_tokens, m)?)?;
    let py = m.py();
    m.add("TailorError", py.get_type::<TailorError>())?;
    m.add("BudgetUnreachableError", py.get_type::<BudgetUnreachableError>())?;
    m.add("InvalidPolicyError", py.get_type::<InvalidPolicyError>())?;
    m.add("InvalidInputError", py.get_type::<InvalidInputError>())?;
    m.add("UnknownCounterError", py.get_type::<UnknownCounterError>())?;
    m.add("SummarizerError", py.get_type::<SummarizerError>())?;
    m.add("CounterError", py.get_type::<CounterError>())?;
    Ok(())
}
