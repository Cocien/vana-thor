# Agent rules for vana-client

vana-client is retail-parity first. Read the topic you are working on:

- [Retail parity](docs/agents/retail-parity.md): match retail, cite address and build, the decompile over LSB.
- [Core or mod](docs/agents/core-or-mod.md): what goes in core, what ships as a mod, what needs clearing first.
- [MODLOG fragments](docs/agents/modlog.md): where RE findings go and what a fragment holds.
- [Branches, commits and PRs](docs/agents/pull-requests.md): topic branches, attribution, dependencies.
- [Checks and tests](docs/agents/checks.md): what must pass before a push; never fake a test.
- [Code style](docs/agents/code-style.md): comments, spelling, short top-level docs.
- [Reviewing PRs](docs/agents/reviews.md): how to write review findings.

For Claude Code, `.claude/settings.json` loads this file at session start and runs a hook before Bash commands:

- Force pushes are blocked (`--force-with-lease` is allowed).
- Pushes to `master`, tag pushes, PR merges and release changes ask first.

The hook reads the command text, so it catches slips, not everything (a script or an alias gets past it). It also
needs `python3` on the path, which Windows often lacks. The rules hold either way.

## Mod catalogue repo

- Local location: `/run/media/charlesc/Data/Cursor Projects/vana-server-catalogue-template/`
- Server / GitHub location: `https://github.com/arusiasotto/vana-server-catalogue-template`
