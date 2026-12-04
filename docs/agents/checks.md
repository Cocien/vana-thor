# Checks and tests

Before pushing, run what CI runs and make it pass:

    scripts/agent/check.sh            # fmt, clippy, test
    scripts/agent/check.sh clippy     # one step

- rustfmt: `cargo fmt --all -- --check`.
- clippy: `cargo clippy --release --locked --all-targets`. Errors fail; warnings don't, as in CI.
- tests: `cargo test --profile ci-test --locked`.

The script prints one line per step and the failures only; full logs go to `target/agent-logs/`.
Hook tests: `python3 .claude/hooks/test_guard.py`.

## Tests

- New or changed behaviour comes with a test where feasible; the PR says so when it doesn't.
- Never fake a test: don't change a test's expectation, skip it or loosen it to make a change pass. If the
  expectation itself was wrong, say why in the PR.
- A gameplay PR says in one line whether and how it was checked live on a server.
- CI covers Linux and Windows. Say in the PR that macOS is untested.
