<!-- vana-thor: start (this block is the fork's; everything below it is upstream's file, kept as it is) -->
> **vana-thor.** This repository is vana-thor, the AYN Thor fork of vana-client (origin `Cocien/vana-thor`).
>
> - **Never push to, or open pull requests or issues on, `arusiasotto/vana-client` or `lenonk/vana-client`.** The
>   `upstream` remote is for fetching only. Where the text below says to open a PR into `master`, that is upstream's
>   rule for upstream's repository and does not apply here.
> - The working branch is **`thor`**. Releases are the `thor-x.y.z` tags.
> - Push only when the owner asks. The hook under `.claude/hooks/` is upstream's and is not enabled here
>   (`.claude/settings.json` is empty).
>
> The rest of this file is upstream's contributor guide, kept unchanged so merges from upstream stay clean. Its notes
> on retail parity, MODLOG and code style describe the client code this fork builds on.
<!-- vana-thor: end -->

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
