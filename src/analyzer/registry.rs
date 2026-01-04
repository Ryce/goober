use super::{Analyzer, JsTsAnalyzer};
use crate::config::Config;
use crate::DeadCodeItem;
use anyhow::Result;
use std::path::Path;

/// Registry of all available analyzers
pub struct Registry {
    analyzers: Vec<Box<dyn Analyzer>>,
}

impl Registry {
    pub fn new() -> Self {
        let mut registry = Self {
            analyzers: Vec::new(),
        };

        // Register built-in analyzers
        registry.register(Box::new(JsTsAnalyzer::new()));

        registry
    }

    /// Register a new analyzer
    pub fn register(&mut self, analyzer: Box<dyn Analyzer>) {
        self.analyzers.push(analyzer);
    }

    /// Analyze a path using all registered analyzers
    pub fn analyze(&self, path: &Path, config: &Config) -> Result<Vec<DeadCodeItem>> {
        let mut all_items = Vec::new();

        for analyzer in &self.analyzers {
            let items = analyzer.analyze(path, config)?;
            all_items.extend(items);
        }

        // Sort by file and line
        all_items.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.column.cmp(&b.column))
        });

        Ok(all_items)
    }

    /// Get list of all supported extensions
    pub fn supported_extensions(&self) -> Vec<&str> {
        self.analyzers
            .iter()
            .flat_map(|a| a.supported_extensions())
            .copied()
            .collect()
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}
