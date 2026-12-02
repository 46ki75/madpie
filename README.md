# madpie

`madpie` is a local task manager. It stores tasks in one SQLite database and needs no running service.

Install the CLI from the repository root with `cargo install --locked --path crates/madpie`, or run it without installing using `cargo run --locked -- <COMMAND>`.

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

## List output

In a terminal, `madpie list` shows a borderless table that wraps long titles to fit the window. Color highlights `blocked` statuses, `urgent` priorities, and overdue deadlines on unresolved tasks. `madpie list --color never` keeps the table without highlighting; setting `NO_COLOR=1` also disables automatic color.

Piping or redirecting the list keeps the original tab-separated format, including its header: `madpie list --all > tasks.tsv`. Use `--color always` only if you want ANSI color codes even in redirected output.

## Database location

`--db <PATH>` overrides `MADPIE_DB`. Both name a **database file**, not a directory. If neither is set, madpie uses:

- **Linux and macOS:** `$XDG_DATA_HOME/madpie/tasks.sqlite3`, or `~/.local/share/madpie/tasks.sqlite3` if `XDG_DATA_HOME` is unset, empty, or relative.
- **Windows:** `madpie\data\tasks.sqlite3` inside the user's Local AppData folder (normally `%LOCALAPPDATA%`).

The CLI creates missing parent directories and runs pending migrations on open. Task output goes to stdout; errors and optional tracing (`RUST_LOG=madpie=debug`) go to stderr.

## Development

`crates/madpie` contains the clap CLI. `crates/madpie-core` owns the task operations, SeaORM entities, and versioned migrations. Read [CONTRIBUTING.md](CONTRIBUTING.md) before making changes.
