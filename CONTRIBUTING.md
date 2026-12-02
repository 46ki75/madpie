# Contributing

## Setup

Install Git, [rustup](https://rustup.rs/), and [mise](https://mise.jdx.dev/) (see
`mise.toml` for the minimum version). From the workspace root:

```sh
rustup toolchain install --no-self-update
mise install aqua:nextest-rs/nextest/cargo-nextest aqua:evilmartians/lefthook aqua:EmbarkStudios/cargo-deny
mise exec -- lefthook install
```

Rustup reads `rust-toolchain.toml`; mise installs the tools from `mise.lock`.
Keep mise on Git's PATH so the commit-message hook works without shell activation.

## Development

- Run `mise run --silent fmt` to format the whole workspace.
- Run `mise run --silent check:quick` for formatting and compilation checks.
- Before opening a PR, run `mise run --silent check`. CI runs the same gate:
  formatting, Clippy, nextest, library doctests, and the dependency license check.
  Linux CI also runs `mise run check:release` to dry-run crates.io publication and
  inspect the packaged licenses and READMEs. Rerun without `--silent` for diagnostics.
- Keep `Cargo.lock` and `mise.lock` up to date when changing dependencies or
  tool pins. Use `mise lock` after changing mise pins and keep any generated
  `.mise/locks/` sidecars unchanged.

Use `type[!]: summary` for commits, with `feat`, `fix`, `chore`, `test`,
`refactor`, or `docs` as the type. Explain breaking changes in the commit body.

## Releasing

Release both crates and the CLI binaries from one tested commit on `main`.
Use one tag (`vX.Y.Z`), including for CLI fixes made only in `madpie-core`.
In the root `Cargo.toml`, update `workspace.package.version` and the version
alongside the `madpie-core` path, then refresh and commit `Cargo.lock`. From the
clean release commit:

1. Run `mise run --silent check` and `mise run --silent check:release -- --tag vX.Y.Z`.
2. Rehearse on GitHub with `gh workflow run release.yml --ref main`. A manual run
   builds and smoke-tests six archives: x86-64 and ARM64 for each of Linux (GNU),
   macOS, and Windows (MSVC). It never signs or publishes. Download the workflow
   artifacts before they expire after one day. Review `THIRD-PARTY-NOTICES.txt`
   in each archive, including the bundled SQLite notice and the exact source
   location for MPL-covered code. To rehearse one target locally, install the
   pinned `cargo-about` with mise and run
   `mise exec -- python3 scripts/package-release.py X.Y.Z TARGET` on that host.
3. **First release only (`0.0.1`):** Authenticate locally to crates.io using a
   short-lived API token allowed to publish both new crates. Run
   `cargo publish --workspace --locked` from that clean commit and revoke the
   token afterward. Do not add a crates.io API token to GitHub secrets.
4. Push the tested commit, then tag it: `git tag -a vX.Y.Z -m 'Release vX.Y.Z'`
   and `git push origin vX.Y.Z`. Protect `v*` tags against unauthorized creation
   and changes. Do not move a published tag or replace a published archive.

Before the **second** release, register `46ki75/madpie`, workflow `release.yml`,
GitHub environment `crates-io` as a [trusted publisher](https://crates.io/docs/trusted-publishing)
for **each** crate. Protect that environment with a reviewer and restrict it to
release tags. Only this job needs crates.io publishing access.

The [tag workflow](.github/workflows/release.yml) validates the version, tests
and smoke-runs each packaged binary, and signs the finished archives with
packslip. For `v0.0.1` it compares the source packages against the manually
published copies; for later tags Cargo publishes the workspace in dependency
order. It then uploads the archives and `packslip.sigstore.json` to a draft and
publishes the GitHub Release. Published release assets are not subject to the
workflow's one-day artifact retention. If a release asset upload fails, rerun
the failed job before the workflow artifacts expire rather than retagging or
republishing a crate. Verify the published install with
`mise exec packslip:github.com/46ki75/madpie@X.Y.Z -- madpie --version`.
