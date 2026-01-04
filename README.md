# Goober

A CLI tool that detects and removes dead code from your JavaScript/TypeScript codebase.

## Installation

### Homebrew (macOS/Linux)

```bash
brew tap ryce/tap
brew install goober
```

### Cargo (Rust)

```bash
cargo install goober
```

### From Source

```bash
git clone https://github.com/ryce/goober.git
cd goober
cargo build --release
```

## Usage

### Scan for dead code

```bash
# Scan current directory (zen mode - just reports)
goober scan

# Scan specific path
goober scan ./src

# Mad-max mode - automatically delete dead code
goober scan --mode mad-max
```

### Watch mode (continuous scanning)

```bash
# Watch for file changes and rescan
goober watch

# Watch with mad-max mode (reports only, doesn't auto-delete in watch)
goober watch --mode mad-max
```

### Git hooks

```bash
# Install pre-commit hook
goober hook install

# Check hook status
goober hook status

# Remove hooks
goober hook uninstall
```

### View/clean reports

```bash
# View current dead code report
goober report

# Clean up flagged dead code
goober clean
```

## Modes

| Mode | Flag | Behavior |
|------|------|----------|
| **Zen** | `--mode zen` | Default. Flags issues in `.goober-report.json` |
| **Mad-Max** | `--mode mad-max` | Automatically deletes dead code |

## What Goober Detects

- **Dead imports** - Imported but never used in the file
- **Unused exports** - Exported but never imported elsewhere
- **Orphan files** - Files that are never imported (coming soon)

## Configuration

Create a `goober.config.json` or `.gooberrc.json` in your project root:

```json
{
  "mode": "zen",
  "ignore": [
    "**/node_modules/**",
    "**/dist/**",
    "**/*.test.*"
  ],
  "include": [
    "**/*.ts",
    "**/*.tsx"
  ],
  "entry_points": [
    "**/index.ts",
    "**/main.ts"
  ]
}
```

## Supported File Types

- `.js`, `.jsx`
- `.ts`, `.tsx`
- `.mjs`, `.mts`

## License

MIT
