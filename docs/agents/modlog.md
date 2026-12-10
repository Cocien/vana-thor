# MODLOG fragments

The RE journal is `MODLOG.md`, an index of every section title, and the area files under `docs/modlog/` that hold
the sections. New RE findings go in a fragment, not straight into an area file.

- File: `docs/modlog/YYYY-MM-DD-<topic>.md`.
- First line: `## <Title> (<date>)`, or `## <Title> (ours, <date>)` for a feature retail doesn't have.
- Confirmed facts only, each with where it was verified (function address and build, or how it was checked).
- Points not yet traced are marked open or inferred.
- Neutral wording: no personal names and no "for <person>".
- No links to documents that aren't in this repository.
- Code cites a section by its title (`MODLOG "<Title>"`), never by the fragment's file name: a fragment is folded
  into the area file that fits, its title added under that file in `MODLOG.md`, and the fragment deleted.
