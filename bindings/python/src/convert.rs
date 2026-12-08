//! Python objects to and from `serde_json::Value`, without writing or parsing JSON text.
//!
//! Numbers keep the exact form `json.dumps` and `json.loads` give them: a float goes through
//! its `repr`, and a number with a fraction or exponent comes back as a `float`, any other as
//! an `int`. Inputs follow `json.dumps`: `dict` (keys `str`, `int`, `float`, `bool` or
//! `None`), `list`, `tuple`, `str`, `int`, `float`, `bool` and `None`.

use std::str::FromStr;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
use serde_json::{Map, Number, Value};

/// Same nesting limit as `serde_json` applies when it parses text; it also stops cycles.
const MAX_DEPTH: usize = 128;

/// Why a Python object could not become JSON. Raised as `InvalidInputError`.
#[derive(Debug)]
pub enum ConvertError {
    Unsupported(String),
    NotFinite(String),
    TooDeep,
    Python(PyErr),
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(kind) => write!(f, "object of type {kind} is not JSON serializable"),
            Self::NotFinite(text) => write!(f, "{text} is not a valid JSON number"),
            Self::TooDeep => write!(f, "nested more than {MAX_DEPTH} levels deep, or circular"),
            Self::Python(err) => write!(f, "{err}"),
        }
    }
}

impl From<PyErr> for ConvertError {
    fn from(err: PyErr) -> Self {
        Self::Python(err)
    }
}

/// Converts a Python object into a JSON value.
pub fn to_value(obj: &Bound<'_, PyAny>) -> Result<Value, ConvertError> {
    to_value_at(obj, 0)
}

fn to_value_at(obj: &Bound<'_, PyAny>, depth: usize) -> Result<Value, ConvertError> {
    if depth > MAX_DEPTH {
        return Err(ConvertError::TooDeep);
    }
    if let Ok(text) = obj.cast::<PyString>() {
        return Ok(Value::String(text.to_str()?.to_owned()));
    }
    if obj.is_none() {
        return Ok(Value::Null);
    }
    if let Ok(flag) = obj.cast::<PyBool>() {
        return Ok(Value::Bool(flag.is_true()));
    }
    if let Ok(int) = obj.cast::<PyInt>() {
        return int_number(int).map(Value::Number);
    }
    if let Ok(float) = obj.cast::<PyFloat>() {
        return float_number(float).map(Value::Number);
    }
    if let Ok(dict) = obj.cast::<PyDict>() {
        let mut map = Map::with_capacity(dict.len());
        for (key, item) in dict.iter() {
            map.insert(key_text(&key)?, to_value_at(&item, depth + 1)?);
        }
        return Ok(Value::Object(map));
    }
    if let Ok(list) = obj.cast::<PyList>() {
        return list.iter().map(|item| to_value_at(&item, depth + 1)).collect::<Result<_, _>>().map(Value::Array);
    }
    if let Ok(tuple) = obj.cast::<PyTuple>() {
        return tuple.iter().map(|item| to_value_at(&item, depth + 1)).collect::<Result<_, _>>().map(Value::Array);
    }
    Err(ConvertError::Unsupported(obj.get_type().name()?.to_string()))
}

fn int_number(int: &Bound<'_, PyInt>) -> Result<Number, ConvertError> {
    if let Ok(small) = int.extract::<i64>() {
        return Ok(small.into());
    }
    if let Ok(large) = int.extract::<u64>() {
        return Ok(large.into());
    }
    let text = int.str()?;
    Number::from_str(text.to_str()?).map_err(|_| ConvertError::NotFinite(text.to_string()))
}

/// `repr` is what `json.dumps` writes, so counts match the JSON path to the character.
fn float_number(float: &Bound<'_, PyFloat>) -> Result<Number, ConvertError> {
    let text = float.repr()?;
    let text = text.to_str()?;
    Number::from_str(text).map_err(|_| ConvertError::NotFinite(text.to_owned()))
}

/// Dictionary keys as `json.dumps` writes them.
fn key_text(key: &Bound<'_, PyAny>) -> Result<String, ConvertError> {
    if let Ok(text) = key.cast::<PyString>() {
        return Ok(text.to_str()?.to_owned());
    }
    if key.is_none() {
        return Ok("null".to_owned());
    }
    if let Ok(flag) = key.cast::<PyBool>() {
        return Ok(if flag.is_true() { "true" } else { "false" }.to_owned());
    }
    if let Ok(int) = key.cast::<PyInt>() {
        return Ok(int_number(int)?.to_string());
    }
    if let Ok(float) = key.cast::<PyFloat>() {
        return Ok(float_number(float)?.to_string());
    }
    Err(ConvertError::Unsupported(format!("{} as a key", key.get_type().name()?)))
}

/// Converts a JSON value into the Python object `json.loads` would return.
pub fn to_python<'py>(py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyAny>> {
    Ok(match value {
        Value::Null => py.None().into_bound(py),
        Value::Bool(flag) => PyBool::new(py, *flag).to_owned().into_any(),
        Value::Number(number) => number_to_python(py, number)?,
        Value::String(text) => PyString::new(py, text).into_any(),
        Value::Array(items) => {
            let list = PyList::empty(py);
            for item in items {
                list.append(to_python(py, item)?)?;
            }
            list.into_any()
        }
        Value::Object(map) => {
            let dict = PyDict::new(py);
            for (key, item) in map {
                dict.set_item(PyString::new(py, key), to_python(py, item)?)?;
            }
            dict.into_any()
        }
    })
}

fn number_to_python<'py>(py: Python<'py>, number: &Number) -> PyResult<Bound<'py, PyAny>> {
    if let Some(small) = number.as_i64() {
        return Ok(small.into_pyobject(py)?.into_any());
    }
    if let Some(large) = number.as_u64() {
        return Ok(large.into_pyobject(py)?.into_any());
    }
    let text = number.to_string();
    if text.contains(['.', 'e', 'E']) {
        let float: f64 = text.parse().expect("serde_json numbers parse as f64");
        return Ok(PyFloat::new(py, float).into_any());
    }
    py.get_type::<PyInt>().call1((text,))
}
