use crate::analyzer::Registry;
use crate::cli::HookAction;
use crate::config::Config;
use crate::hooks;
use crate::reporter::{ConsoleReporter, JsonReporter, Reporter};
use crate::watcher::Daemon;
use crate::Mode;
use anyhow::{Context, Result};
use colored::*;
use std::path::PathBuf;

/// Execute the scan command
pub async fn scan(path: PathBuf, mode: Option<Mode>, config: &Config) -> Result<()> {
    let mode = mode.unwrap_or(config.mode.unwrap_or_default());
    let path = path.canonicalize().context("Failed to resolve path")?;

    println!(
        "{} Scanning {} in {} mode...\n",
        "goober".cyan().bold(),
        path.display().to_string().yellow(),
        mode.to_string().magenta()
    );

    // Create analyzer registry and run analysis
    let registry = Registry::new();
    let items = registry.analyze(&path, config)?;

    if items.is_empty() {
        println!("{}", "No dead code found! Your codebase is clean.".green().bold());
        return Ok(());
    }

    // Report findings
    let console_reporter = ConsoleReporter::new();
    console_reporter.report(&items)?;

    match mode {
        Mode::Zen => {
            // Write to report file
            let json_reporter = JsonReporter::new(&path);
            json_reporter.report(&items)?;
            println!(
                "\n{} {} issues flagged in {}",
                "zen mode:".cyan(),
                items.len().to_string().yellow(),
                ".goober-report.json".green()
            );
        }
        Mode::MadMax => {
            // Actually delete the dead code
            println!("\n{} Deleting dead code...", "mad-max mode:".red().bold());
            let deleted = delete_dead_code(&items)?;
            println!(
                "{}",
                format!("Deleted {} items.", deleted).red().bold()
            );
        }
    }

    Ok(())
}

/// Execute the watch command
pub async fn watch(path: PathBuf, mode: Option<Mode>, config: &Config) -> Result<()> {
    let mode = mode.unwrap_or(config.mode.unwrap_or_default());
    let path = path.canonicalize().context("Failed to resolve path")?;

    println!(
        "{} Watching {} in {} mode...\n",
        "goober".cyan().bold(),
        path.display().to_string().yellow(),
        mode.to_string().magenta()
    );
    println!("Press {} to stop.\n", "Ctrl+C".yellow());

    let daemon = Daemon::new(path, mode, config.clone());
    daemon.run().await?;

    Ok(())
}

/// Execute hook commands
pub async fn hook(action: HookAction, _config: &Config) -> Result<()> {
    match action {
        HookAction::Install { hooks: hook_types } => {
            hooks::install(&hook_types)?;
            println!(
                "{} Git hooks installed successfully!",
                "goober".cyan().bold()
            );
        }
        HookAction::Uninstall => {
            hooks::uninstall()?;
            println!(
                "{} Git hooks removed.",
                "goober".cyan().bold()
            );
        }
        HookAction::Status => {
            hooks::status()?;
        }
    }
    Ok(())
}

/// Execute the clean command (remove dead code from report)
pub async fn clean(config: &Config) -> Result<()> {
    let report_path = config
        .report_path
        .clone()
        .unwrap_or_else(|| PathBuf::from(".goober-report.json"));

    if !report_path.exists() {
        println!("{}", "No report file found. Run 'goober scan' first.".yellow());
        return Ok(());
    }

    let content = std::fs::read_to_string(&report_path)?;
    let report: crate::reporter::Report = serde_json::from_str(&content)?;

    if report.items.is_empty() {
        println!("{}", "Report is empty. Nothing to clean.".green());
        return Ok(());
    }

    println!(
        "{} Cleaning {} items from report...",
        "goober".cyan().bold(),
        report.items.len().to_string().yellow()
    );

    let deleted = delete_dead_code(&report.items)?;

    // Clear the report
    std::fs::remove_file(&report_path)?;

    println!(
        "{}",
        format!("Cleaned {} items. Report cleared.", deleted).green().bold()
    );

    Ok(())
}

/// Execute the report command (view current report)
pub async fn report(config: &Config) -> Result<()> {
    let report_path = config
        .report_path
        .clone()
        .unwrap_or_else(|| PathBuf::from(".goober-report.json"));

    if !report_path.exists() {
        println!("{}", "No report file found. Run 'goober scan' first.".yellow());
        return Ok(());
    }

    let content = std::fs::read_to_string(&report_path)?;
    let report: crate::reporter::Report = serde_json::from_str(&content)?;

    if report.items.is_empty() {
        println!("{}", "No dead code found! Your codebase is clean.".green().bold());
        return Ok(());
    }

    let console_reporter = ConsoleReporter::new();
    console_reporter.report(&report.items)?;

    println!(
        "\n{} {} total issues",
        "Summary:".cyan().bold(),
        report.items.len().to_string().yellow()
    );

    Ok(())
}

/// Delete dead code items from files
fn delete_dead_code(items: &[crate::DeadCodeItem]) -> Result<usize> {
    use std::collections::HashMap;
    use std::fs;

    // Group items by file
    let mut by_file: HashMap<&str, Vec<&crate::DeadCodeItem>> = HashMap::new();
    for item in items {
        by_file.entry(&item.file).or_default().push(item);
    }

    let mut deleted = 0;

    for (file_path, file_items) in by_file {
        let content = match fs::read_to_string(file_path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let lines: Vec<&str> = content.lines().collect();
        let mut lines_to_remove: Vec<usize> = Vec::new();

        for item in &file_items {
            if let Some((start_line, _, end_line, _)) = item.span {
                for line in start_line..=end_line {
                    if line > 0 && line <= lines.len() {
                        lines_to_remove.push(line - 1); // Convert to 0-indexed
                    }
                }
            } else {
                // Fall back to just the line number
                if item.line > 0 && item.line <= lines.len() {
                    lines_to_remove.push(item.line - 1);
                }
            }
            deleted += 1;
        }

        // Remove duplicate line indices and sort in reverse order
        lines_to_remove.sort_unstable();
        lines_to_remove.dedup();
        lines_to_remove.reverse();

        // Create new content without the dead code lines
        let mut new_lines: Vec<&str> = lines.clone();
        for line_idx in lines_to_remove {
            if line_idx < new_lines.len() {
                new_lines.remove(line_idx);
            }
        }

        let new_content = new_lines.join("\n");

        // Add trailing newline if original had one
        let new_content = if content.ends_with('\n') {
            format!("{}\n", new_content)
        } else {
            new_content
        };

        fs::write(file_path, new_content)?;

        println!(
            "  {} {}",
            "modified:".yellow(),
            file_path
        );
    }

    Ok(deleted)
}
