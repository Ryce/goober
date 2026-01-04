use crate::Mode;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

/// Goober - Dead code detection CLI
///
/// A tool that finds and handles unused code in your codebase.
/// Run in zen mode to just flag issues, or mad-max mode to auto-delete.
#[derive(Parser, Debug)]
#[command(name = "goober")]
#[command(author, version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct Args {
    /// Path to configuration file
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Scan for dead code (one-time analysis)
    Scan {
        /// Path to scan (defaults to current directory)
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Operating mode
        #[arg(short, long, value_parser = parse_mode)]
        mode: Option<Mode>,
    },

    /// Watch for changes and continuously scan
    Watch {
        /// Path to watch (defaults to current directory)
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Operating mode
        #[arg(short, long, value_parser = parse_mode)]
        mode: Option<Mode>,
    },

    /// Manage git hooks
    Hook {
        /// Hook action to perform
        #[command(subcommand)]
        action: HookAction,
    },

    /// Remove dead code flagged in the report
    Clean,

    /// View the current dead code report
    Report,
}

#[derive(Subcommand, Debug, Clone)]
pub enum HookAction {
    /// Install git hooks for automatic scanning
    Install {
        /// Hook types to install
        #[arg(short, long, value_delimiter = ',', default_value = "pre-commit")]
        hooks: Vec<GitHook>,
    },
    /// Remove installed git hooks
    Uninstall,
    /// Show status of installed hooks
    Status,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum GitHook {
    PreCommit,
    PostCommit,
}

impl std::fmt::Display for GitHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GitHook::PreCommit => write!(f, "pre-commit"),
            GitHook::PostCommit => write!(f, "post-commit"),
        }
    }
}

fn parse_mode(s: &str) -> Result<Mode, String> {
    s.parse()
}
