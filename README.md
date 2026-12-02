# madpie

`madpie` is a local task manager. It stores tasks in one SQLite database and needs no running service.

## Installation

### With mise

Install the signed prebuilt binary with [mise](https://mise.jdx.dev/):

```sh
mise use -g packslip:github.com/46ki75/madpie
```

New releases may be held back by mise's [minimum release age](https://mise.jdx.dev/security.html#minimum-release-age).

### With Cargo

Build and install from [crates.io](https://crates.io/crates/madpie):

```sh
cargo install --locked madpie
```

### Manual download

Download and extract an archive from [GitHub Releases](https://github.com/46ki75/madpie/releases). Prebuilt binaries are available for x86-64 and ARM64 on Linux (glibc), macOS, and Windows.

## Quick start

```sh
madpie add "Renew passport"                     # prints the new ID (1 in an empty database)
madpie edit 1 --priority high --due 2028-02-29
madpie list                                     # unresolved tasks
madpie show 1                                   # includes the full description
madpie edit 1 --status done
madpie list --resolved
```

New tasks start in `inbox` with `unset` priority. Use `list --all` for every task or `list --status in-progress` for a single status. Resolving a task does not delete it: `edit 1 --status inbox` reopens it. Use `madpie help add` and `madpie help edit` for all fields and allowed values.

A deadline is optional. Pass `--due 2028-02-29` for a calendar date or `--due 2028-02-29T17:00:00-05:00` for an instant (displayed in UTC). Edits leave omitted fields alone; use `--clear-due` or `--clear-description` to remove a value.

## Editing and exchanging Markdown

Use `madpie edit 1 --editor` (`-e`) to edit just the description. Madpie opens a temporary `.md` file in `$VISUAL`, falling back to `$EDITOR`. Set one to an editor that waits until the file is closed, for example `VISUAL="code --wait"` or `EDITOR=nvim`. Editor arguments and quoted paths are supported. A failed editor saves nothing; an unchanged draft leaves the description alone. Emptying the draft clears the description.

To exchange a whole task, use YAML frontmatter for its fields and Markdown for the description:

```markdown
---
title: Review the release notes
status: in-progress
priority: high
due: "2028-02-29"
---
Check the **installation instructions**.
```

`madpie export 1 > task.md` writes that format. `madpie import task.md` (or `madpie import -` for stdin) always creates a **new task**; no database ID travels with the file. Only `title` is required. The body starts immediately after the closing `---` line, and its whitespace is preserved.

## List output

In a terminal, `madpie list` shows a borderless table that wraps long titles to fit the window. Color highlights `blocked` statuses, `urgent` priorities, and overdue deadlines on unresolved tasks. `madpie list --color never` keeps the table without highlighting; setting `NO_COLOR=1` also disables automatic color.

Piping or redirecting the list keeps the original tab-separated format, including its header: `madpie list --all > tasks.tsv`. Use `--color always` only if you want ANSI color codes even in redirected output.

## Database location

`--db <PATH>` overrides `MADPIE_DB`. Both name a **database file**, not a directory. If neither is set, madpie uses:

- **Linux and macOS:** `$XDG_DATA_HOME/madpie/tasks.sqlite3`, or `~/.local/share/madpie/tasks.sqlite3` if `XDG_DATA_HOME` is unset, empty, or relative.
- **Windows:** `madpie\data\tasks.sqlite3` inside the user's Local AppData folder (normally `%LOCALAPPDATA%`).

The CLI creates missing parent directories and runs pending migrations on open. Task output goes to stdout; errors and optional tracing (`RUST_LOG=madpie=debug`) go to stderr.

## License

`madpie` and `madpie-core` are available under either the [MIT license](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option. Binary release archives include separate notices for their dependencies.

## Development

`crates/madpie` contains the clap CLI. `crates/madpie-core` owns the task operations, SeaORM entities, and versioned migrations. Read [CONTRIBUTING.md](CONTRIBUTING.md) before making changes.

From a checkout, use `cargo install --locked --path crates/madpie` to install your build or `cargo run --locked -- <COMMAND>` to run it without installing.
