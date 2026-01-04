mod console;
mod json;

pub use console::ConsoleReporter;
pub use json::{JsonReporter, Report};

use crate::DeadCodeItem;
use anyhow::Result;

/// Trait for reporting dead code findings
pub trait Reporter {
    fn report(&self, items: &[DeadCodeItem]) -> Result<()>;
}
