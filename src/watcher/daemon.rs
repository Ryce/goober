use crate::analyzer::Registry;
use crate::config::Config;
use crate::reporter::{ConsoleReporter, JsonReporter, Reporter};
use crate::Mode;
use anyhow::Result;
use colored::*;
use notify::RecursiveMode;
use notify_debouncer_mini::new_debouncer;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::Duration;

pub struct Daemon {
    path: PathBuf,
    mode: Mode,
    config: Config,
}

impl Daemon {
    pub fn new(path: PathBuf, mode: Mode, config: Config) -> Self {
        Self { path, mode, config }
    }

    pub async fn run(&self) -> Result<()> {
        let (tx, rx) = channel();

        // Create a debouncer that waits 500ms after the last event
        let mut debouncer = new_debouncer(Duration::from_millis(500), tx)?;

        // Watch the path recursively
        debouncer
            .watcher()
            .watch(&self.path, RecursiveMode::Recursive)?;

        println!(
            "{} Watching for changes in {}",
            "goober".cyan().bold(),
            self.path.display().to_string().yellow()
        );

        // Initial scan
        self.run_scan().await?;

        // Watch for events
        loop {
            match rx.recv() {
                Ok(Ok(events)) => {
                    // Filter to only include relevant file changes
                    let relevant: Vec<_> = events
                        .iter()
                        .filter(|e| {
                            let path = &e.path;

                            // Check if it's a file we care about
                            let ext = path
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("");

                            let supported = ["js", "jsx", "ts", "tsx", "mjs", "mts"];
                            if !supported.contains(&ext) {
                                return false;
                            }

                            // Check ignore patterns
                            if self.config.should_ignore(path) {
                                return false;
                            }

                            true
                        })
                        .collect();

                    if !relevant.is_empty() {
                        println!(
                            "\n{} Detected changes, rescanning...",
                            "goober".cyan().bold()
                        );

                        // Print changed files
                        for event in &relevant {
                            println!(
                                "  {} {}",
                                "changed:".dimmed(),
                                event.path.display()
                            );
                        }
                        println!();

                        self.run_scan().await?;
                    }
                }
                Ok(Err(errors)) => {
                    eprintln!(
                        "{} Watch errors: {:?}",
                        "error:".red().bold(),
                        errors
                    );
                }
                Err(e) => {
                    eprintln!("{} Channel error: {}", "error:".red().bold(), e);
                    break;
                }
            }
        }

        Ok(())
    }

    async fn run_scan(&self) -> Result<()> {
        let registry = Registry::new();
        let items = registry.analyze(&self.path, &self.config)?;

        if items.is_empty() {
            println!(
                "{}",
                "No dead code found! Your codebase is clean.".green().bold()
            );
            return Ok(());
        }

        // Report findings
        let console_reporter = ConsoleReporter::new();
        console_reporter.report(&items)?;

        match self.mode {
            Mode::Zen => {
                let json_reporter = JsonReporter::new(&self.path);
                json_reporter.report(&items)?;
                println!(
                    "{} {} issues flagged in {}",
                    "zen mode:".cyan(),
                    items.len().to_string().yellow(),
                    ".goober-report.json".green()
                );
            }
            Mode::MadMax => {
                println!(
                    "\n{} Would delete {} items (dry-run in watch mode)",
                    "mad-max mode:".red().bold(),
                    items.len().to_string().yellow()
                );
                println!(
                    "{}",
                    "Run 'goober scan --mode mad-max' to actually delete.".dimmed()
                );
            }
        }

        Ok(())
    }
}
