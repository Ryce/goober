use crate::Mode;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Goober configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    /// Default operating mode
    #[serde(default)]
    pub mode: Option<Mode>,

    /// Patterns to ignore (glob patterns)
    #[serde(default)]
    pub ignore: Vec<String>,

    /// Patterns to include (glob patterns)
    #[serde(default)]
    pub include: Vec<String>,

    /// Path to the report file
    #[serde(default)]
    pub report_path: Option<PathBuf>,

    /// Git hooks configuration
    #[serde(default)]
    pub hooks: HooksConfig,

    /// Entry points (files that should never be marked as unused)
    #[serde(default)]
    pub entry_points: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HooksConfig {
    /// Enable pre-commit hook
    #[serde(default)]
    pub pre_commit: bool,

    /// Enable post-commit hook
    #[serde(default)]
    pub post_commit: bool,

    /// Mode to use in hooks (defaults to zen)
    #[serde(default)]
    pub mode: Option<Mode>,
}

impl Config {
    /// Load configuration from a file or search for config in standard locations
    pub fn load(path: Option<&Path>) -> Result<Self> {
        // If explicit path provided, use it
        if let Some(path) = path {
            return Self::load_from_file(path);
        }

        // Search for config in standard locations
        let config_names = [
            "goober.config.json",
            ".gooberrc.json",
            ".gooberrc",
        ];

        // Check current directory
        for name in &config_names {
            let path = PathBuf::from(name);
            if path.exists() {
                return Self::load_from_file(&path);
            }
        }

        // Check home directory
        if let Some(home) = dirs::home_dir() {
            for name in &config_names {
                let path = home.join(name);
                if path.exists() {
                    return Self::load_from_file(&path);
                }
            }
        }

        // Return default config if no file found
        Ok(Self::default_config())
    }

    fn load_from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path.display()))?;

        let config: Self = serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse config file: {}", path.display()))?;

        Ok(config)
    }

    fn default_config() -> Self {
        Self {
            mode: Some(Mode::Zen),
            ignore: vec![
                "**/node_modules/**".to_string(),
                "**/dist/**".to_string(),
                "**/build/**".to_string(),
                "**/.git/**".to_string(),
                "**/coverage/**".to_string(),
                "**/*.test.*".to_string(),
                "**/*.spec.*".to_string(),
                "**/__tests__/**".to_string(),
            ],
            include: vec![
                "**/*.ts".to_string(),
                "**/*.tsx".to_string(),
                "**/*.js".to_string(),
                "**/*.jsx".to_string(),
                "**/*.mjs".to_string(),
                "**/*.mts".to_string(),
            ],
            report_path: Some(PathBuf::from(".goober-report.json")),
            hooks: HooksConfig::default(),
            entry_points: vec![
                "**/index.ts".to_string(),
                "**/index.js".to_string(),
                "**/main.ts".to_string(),
                "**/main.js".to_string(),
                "**/app.ts".to_string(),
                "**/app.js".to_string(),
            ],
        }
    }

    /// Check if a path should be ignored
    pub fn should_ignore(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();

        for pattern in &self.ignore {
            if let Ok(glob) = glob::Pattern::new(pattern) {
                if glob.matches(&path_str) {
                    return true;
                }
            }
        }

        false
    }

    /// Check if a path should be included
    pub fn should_include(&self, path: &Path) -> bool {
        if self.include.is_empty() {
            return true;
        }

        let path_str = path.to_string_lossy();

        for pattern in &self.include {
            if let Ok(glob) = glob::Pattern::new(pattern) {
                if glob.matches(&path_str) {
                    return true;
                }
            }
        }

        false
    }

    /// Check if a file is an entry point
    pub fn is_entry_point(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();

        for pattern in &self.entry_points {
            if let Ok(glob) = glob::Pattern::new(pattern) {
                if glob.matches(&path_str) {
                    return true;
                }
            }
        }

        false
    }
}
