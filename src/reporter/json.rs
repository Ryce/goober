use super::Reporter;
use crate::{DeadCodeItem, DeadCodeKind, Mode};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub struct JsonReporter {
    output_path: PathBuf,
}

impl JsonReporter {
    pub fn new(base_path: &Path) -> Self {
        let output_path = base_path.join(".goober-report.json");
        Self { output_path }
    }

    pub fn with_path(output_path: PathBuf) -> Self {
        Self { output_path }
    }
}

impl Reporter for JsonReporter {
    fn report(&self, items: &[DeadCodeItem]) -> Result<()> {
        let mut summary = ReportSummary::default();

        for item in items {
            summary.total += 1;
            match item.kind {
                DeadCodeKind::UnusedExport => summary.unused_exports += 1,
                DeadCodeKind::DeadImport => summary.dead_imports += 1,
                DeadCodeKind::UnusedFunction => summary.unused_functions += 1,
                DeadCodeKind::UnusedVariable => summary.unused_variables += 1,
                DeadCodeKind::UnusedType => summary.unused_types += 1,
                DeadCodeKind::OrphanFile => summary.orphan_files += 1,
            }
        }

        let report = Report {
            generated_at: Utc::now(),
            mode: Mode::Zen,
            items: items.to_vec(),
            summary,
        };

        let content = serde_json::to_string_pretty(&report)?;
        std::fs::write(&self.output_path, content)?;

        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    pub generated_at: DateTime<Utc>,
    pub mode: Mode,
    pub items: Vec<DeadCodeItem>,
    pub summary: ReportSummary,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ReportSummary {
    pub total: usize,
    pub unused_exports: usize,
    pub dead_imports: usize,
    pub unused_functions: usize,
    pub unused_variables: usize,
    pub unused_types: usize,
    pub orphan_files: usize,
}
