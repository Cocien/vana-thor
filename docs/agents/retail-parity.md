# Retail parity

- vana-client is retail-parity first. Behaviour traced from the retail DLL matches it as closely as feasible: write
  sites, conditions, order.
- Don't copy existing code that deviates from retail. Fix a deviation you find in the same PR when feasible;
  otherwise flag it in the PR.
- Cite every retail function by address and build, the newest build first, e.g. `FUN_100aed00` (30261102_0).
- Mark anything not traced as inferred.
- Packet layouts come from the decompile; LSB's code and traffic are secondary evidence only.
- A PR that targets LSB behaviour (something LSB does that retail doesn't) says so: an `LSB:` prefix on its title
  and a line in its body naming what retail does instead.
- Never commit decompiled retail code, DLL bytes, DAT files or packet logs.
- Never put logs holding account names, passwords or chat in PRs or issues.
