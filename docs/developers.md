# For developers

- The RE journal records every reverse-engineered fact the code relies on: addresses in the original executable,
  DAT formats, packets. Anything inferred rather than read from the binary is marked as inferred. `MODLOG.md` is
  its index: every section title under the area file in `docs/modlog/` that holds it. Read the relevant section
  before changing behaviour, and add what you learn (`docs/agents/modlog.md`).
- `cargo test --profile ci-test --locked` runs the tests as CI does. Tests that need the game data skip themselves
  when it isn't installed.
- GPU tests also skip when there is no graphics adapter. CI runs clippy (`cargo clippy --release --locked
  --all-targets`) and fails on unformatted code (`cargo fmt --all -- --check`).
- The `FFXI_CONFIG` environment variable points a run at another config file, so test runs never write yours.
- Offscreen tools render parts of the client to PNG without opening a window, for example `zone-shot`, `npc-shot`,
  `char-shot`, `select-shot`, `creator-shot` and `cs-shot`. Others decode game files: `dat-info`, `ui-dump`,
  `event-dump`, `msg-dump`. Run `vana-client --help` for the full list.
- `play --input '<script>'` drives the client from a script for test runs (see `client/script.rs`).
