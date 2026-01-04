use super::Reporter;
use crate::{DeadCodeItem, DeadCodeKind};
use anyhow::Result;
use colored::*;
use std::collections::HashMap;

pub struct ConsoleReporter;

impl ConsoleReporter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ConsoleReporter {
    fn default() -> Self {
        Self::new()
    }
}

impl Reporter for ConsoleReporter {
    fn report(&self, items: &[DeadCodeItem]) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }

        // Group by file
        let mut by_file: HashMap<&str, Vec<&DeadCodeItem>> = HashMap::new();
        for item in items {
            by_file.entry(&item.file).or_default().push(item);
        }

        // Sort files
        let mut files: Vec<_> = by_file.keys().collect();
        files.sort();

        for file in files {
            let file_items = by_file.get(*file).unwrap();

            println!("{}", format!("{}:", file).yellow().bold());

            for item in file_items {
                let kind_color = match item.kind {
                    DeadCodeKind::UnusedExport => "export".red(),
                    DeadCodeKind::DeadImport => "import".magenta(),
                    DeadCodeKind::UnusedFunction => "function".blue(),
                    DeadCodeKind::UnusedVariable => "variable".cyan(),
                    DeadCodeKind::UnusedType => "type".green(),
                    DeadCodeKind::OrphanFile => "file".yellow(),
                };

                println!(
                    "  {} {}:{} {} - {}",
                    kind_color,
                    item.line.to_string().dimmed(),
                    item.column.to_string().dimmed(),
                    item.symbol.white().bold(),
                    item.message.dimmed()
                );
            }

            println!();
        }

        // Summary
        let mut counts: HashMap<DeadCodeKind, usize> = HashMap::new();
        for item in items {
            *counts.entry(item.kind).or_default() += 1;
        }

        println!("{}", "Summary:".cyan().bold());
        for (kind, count) in counts {
            println!("  {} {}", count.to_string().yellow(), kind.to_string().dimmed());
        }

        Ok(())
    }
}
