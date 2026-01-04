mod js_ts;
mod registry;

pub use js_ts::JsTsAnalyzer;
pub use registry::Registry;

use crate::config::Config;
use crate::DeadCodeItem;
use anyhow::Result;
use std::path::Path;

/// Trait for language-specific analyzers
pub trait Analyzer: Send + Sync {
    /// Returns the file extensions this analyzer supports
    fn supported_extensions(&self) -> &[&str];

    /// Analyze a directory and return dead code items
    fn analyze(&self, path: &Path, config: &Config) -> Result<Vec<DeadCodeItem>>;

    /// Get a human-readable name for this analyzer
    fn name(&self) -> &str;
}
