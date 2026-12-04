# Branches, commits and pull requests

- `master` is the only long-lived branch. Work on a topic branch and open a PR into `master`. The hook asks
  before a push to `master`, which needs the maintainer's OK.
- One PR per change. Link the issue it closes with "Fixes #N".
- Any change to a standard mod under `crates/vana-client/assets/mods/` bumps the mod's version and regenerates the
  catalogue: `VANA_WRITE_CATALOGUE=1 cargo test -p vana-client standard_mods_listed`.
- Commit messages: a short subject, and a body saying why.
- Keep a PR branch current by merging `master` into it. No rebase or force-push once review has started; the hook
  blocks `--force` and `+` refspecs (`--force-with-lease` is allowed).
- Push to someone else's PR branch only when its author or the maintainer asks.
- Work an agent took part in is attributed: a `Co-Authored-By` trailer on its commits, or a note in the PR body.
- New crates and dependency bumps only with the maintainer's OK.
- Agents never merge PRs, push tags or create releases without the maintainer's OK. The hook asks first.
