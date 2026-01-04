pub mod analyzer;
pub mod cli;
pub mod commands;
pub mod config;
pub mod hooks;
pub mod reporter;
pub mod watcher;

use serde::{Deserialize, Serialize};

/// The mode in which Goober operates
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Just flag issues in a report file (default)
    #[default]
    Zen,
    /// Automatically delete dead code
    MadMax,
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Mode::Zen => write!(f, "zen"),
            Mode::MadMax => write!(f, "mad-max"),
        }
    }
}

impl std::str::FromStr for Mode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "zen" | "chill" => Ok(Mode::Zen),
            "mad-max" | "madmax" => Ok(Mode::MadMax),
            _ => Err(format!("Unknown mode: {}. Use 'zen' or 'mad-max'", s)),
        }
    }
}

/// Represents a piece of dead code found by an analyzer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeadCodeItem {
    /// The file path where the dead code was found
    pub file: String,
    /// The line number (1-indexed)
    pub line: usize,
    /// The column number (1-indexed)
    pub column: usize,
    /// The symbol name (function, variable, export, etc.)
    pub symbol: String,
    /// The kind of dead code
    pub kind: DeadCodeKind,
    /// Human-readable message
    pub message: String,
    /// The span of code that can be removed (start_line, start_col, end_line, end_col)
    pub span: Option<(usize, usize, usize, usize)>,
}

/// Types of dead code that can be detected
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadCodeKind {
    /// An export that is never imported anywhere
    UnusedExport,
    /// An import that is never used in the file
    DeadImport,
    /// A function that is never called
    UnusedFunction,
    /// A variable that is never read
    UnusedVariable,
    /// A type/interface that is never used
    UnusedType,
    /// A file that is never imported
    OrphanFile,
}

impl std::fmt::Display for DeadCodeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeadCodeKind::UnusedExport => write!(f, "unused export"),
            DeadCodeKind::DeadImport => write!(f, "dead import"),
            DeadCodeKind::UnusedFunction => write!(f, "unused function"),
            DeadCodeKind::UnusedVariable => write!(f, "unused variable"),
            DeadCodeKind::UnusedType => write!(f, "unused type"),
            DeadCodeKind::OrphanFile => write!(f, "orphan file"),
        }
    }
}
