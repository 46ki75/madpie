# Contributing

## Setup

Install Git, [rustup](https://rustup.rs/), and [mise](https://mise.jdx.dev/) (see
`mise.toml` for the minimum version). From the workspace root:

```sh
rustup toolchain install --no-self-update
mise install aqua:nextest-rs/nextest/cargo-nextest aqua:evilmartians/lefthook
mise exec -- lefthook install
```

Rustup reads `rust-toolchain.toml`; mise installs the tools from `mise.lock`.
Keep mise on Git's PATH so the commit-message hook works without shell activation.

## Development

- Run `mise run --silent fmt` to format the whole workspace.
- Run `mise run --silent check:quick` for formatting and compilation checks.
- Before opening a PR, run `mise run --silent check`. CI runs the same gate:
  formatting, Clippy, nextest, and library doctests. Rerun without `--silent`
  for diagnostics.
- Keep `Cargo.lock` and `mise.lock` up to date when changing dependencies or
  tool pins. Use `mise lock` after changing mise pins and keep any generated
  `.mise/locks/` sidecars unchanged.

Use `type[!]: summary` for commits, with `feat`, `fix`, `chore`, `test`,
`refactor`, or `docs` as the type. Explain breaking changes in the commit body.
