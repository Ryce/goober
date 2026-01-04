use crate::cli::GitHook;
use anyhow::{Context, Result};
use colored::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

const HOOK_MARKER: &str = "# Managed by goober - do not edit";

/// Get the .git/hooks directory
fn get_hooks_dir() -> Result<PathBuf> {
    // Start from current directory and walk up to find .git
    let mut current = std::env::current_dir()?;

    loop {
        let git_dir = current.join(".git");
        if git_dir.is_dir() {
            return Ok(git_dir.join("hooks"));
        }

        if !current.pop() {
            anyhow::bail!("Not in a git repository");
        }
    }
}

/// Generate hook script content
fn generate_hook_script(hook_type: &GitHook) -> String {
    let mode = match hook_type {
        GitHook::PreCommit => "zen",
        GitHook::PostCommit => "zen",
    };

    format!(
        r#"#!/bin/sh
{marker}

# Run goober dead code analysis
goober scan --mode {mode}

# For pre-commit, you can optionally block commits with dead code
# Uncomment the following to enforce clean code:
# if goober scan --mode zen 2>/dev/null | grep -q "issues flagged"; then
#     echo "Dead code detected! Clean up before committing."
#     exit 1
# fi
"#,
        marker = HOOK_MARKER,
        mode = mode
    )
}

/// Install git hooks
pub fn install(hook_types: &[GitHook]) -> Result<()> {
    let hooks_dir = get_hooks_dir()?;

    // Create hooks directory if it doesn't exist
    if !hooks_dir.exists() {
        fs::create_dir_all(&hooks_dir)?;
    }

    for hook_type in hook_types {
        let hook_name = hook_type.to_string();
        let hook_path = hooks_dir.join(&hook_name);

        // Check if hook already exists and is not ours
        if hook_path.exists() {
            let content = fs::read_to_string(&hook_path)?;
            if !content.contains(HOOK_MARKER) {
                println!(
                    "{} {} hook already exists (not managed by goober)",
                    "warning:".yellow().bold(),
                    hook_name
                );
                println!(
                    "  {}",
                    "Backup your existing hook and remove it to install.".dimmed()
                );
                continue;
            }
        }

        // Write the hook script
        let script = generate_hook_script(hook_type);
        fs::write(&hook_path, &script)
            .with_context(|| format!("Failed to write {} hook", hook_name))?;

        // Make it executable
        let mut perms = fs::metadata(&hook_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&hook_path, perms)?;

        println!(
            "  {} {} hook",
            "installed:".green(),
            hook_name.cyan()
        );
    }

    Ok(())
}

/// Uninstall all goober git hooks
pub fn uninstall() -> Result<()> {
    let hooks_dir = get_hooks_dir()?;

    let hook_names = ["pre-commit", "post-commit"];

    for hook_name in hook_names {
        let hook_path = hooks_dir.join(hook_name);

        if !hook_path.exists() {
            continue;
        }

        let content = fs::read_to_string(&hook_path)?;
        if content.contains(HOOK_MARKER) {
            fs::remove_file(&hook_path)?;
            println!(
                "  {} {} hook",
                "removed:".yellow(),
                hook_name.cyan()
            );
        }
    }

    Ok(())
}

/// Show status of installed hooks
pub fn status() -> Result<()> {
    let hooks_dir = get_hooks_dir()?;

    println!("{}", "Git hooks status:".cyan().bold());

    let hook_names = ["pre-commit", "post-commit"];

    for hook_name in hook_names {
        let hook_path = hooks_dir.join(hook_name);

        let status = if !hook_path.exists() {
            "not installed".dimmed()
        } else {
            let content = fs::read_to_string(&hook_path)?;
            if content.contains(HOOK_MARKER) {
                "installed (goober)".green()
            } else {
                "installed (external)".yellow()
            }
        };

        println!("  {} - {}", hook_name.white(), status);
    }

    Ok(())
}
