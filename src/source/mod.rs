pub mod cli_probe;
pub mod cost_scanner;
pub mod oauth;
pub mod web;

use anyhow::Result;
use std::fmt;

use crate::types::ApiResponse;

pub enum SourceError {
    NotAvailable(String),
    Failed(anyhow::Error),
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::NotAvailable(msg) => write!(f, "not available: {msg}"),
            SourceError::Failed(err) => write!(f, "failed: {err}"),
        }
    }
}

pub trait UsageSource {
    fn name(&self) -> &'static str;
    fn try_fetch(&self) -> Result<ApiResponse, SourceError>;
}

pub fn fetch_with_failover(sources: &[&dyn UsageSource]) -> Result<(ApiResponse, &'static str)> {
    let mut last_error: Option<anyhow::Error> = None;

    for source in sources {
        match source.try_fetch() {
            Ok(response) => return Ok((response, source.name())),
            Err(SourceError::NotAvailable(reason)) => {
                eprintln!("claude-code-stats: {} skipped: {}", source.name(), reason);
            }
            Err(SourceError::Failed(err)) => {
                eprintln!("claude-code-stats: {} failed: {}", source.name(), err);
                last_error = Some(err);
            }
        }
    }

    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("no usage sources available")))
}
