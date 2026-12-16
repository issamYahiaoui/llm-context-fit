//! Fit a conversation into a token budget without breaking it.
//!
//! Layers, dependencies pointing inward:
//! - [`domain`]: messages, policies, structural truncation, the report. Pure.
//! - [`ports`]: the token counter and summariser interfaces.
//! - [`application`]: the `fit` use case.
//! - [`adapters`]: token counter implementations.

pub mod adapters;
pub mod application;
pub mod domain;
pub mod error;
pub mod ports;

pub use adapters::{CharEstimate, counter_by_name};
#[cfg(any(feature = "o200k", feature = "cl100k"))]
pub use adapters::{Encoding, Tiktoken};
pub use application::fit::{FitOutcome, fit};
pub use application::fit_json::{fit_json, fit_json_with_counter, fit_value_with_counter};
pub use domain::message::Message;
pub use domain::policy::{Policy, Strategy, TextMode};
pub use domain::report::{Change, Report, TruncationKind};
pub use error::FitError;
pub use ports::{Summarizer, TokenCounter};
