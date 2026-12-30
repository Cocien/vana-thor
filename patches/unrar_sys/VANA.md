# unrar_sys patch

unrar_sys **0.5.8**, vendored so `[patch.crates-io]` can replace the crates.io crate for Android without
editing `~/.cargo/registry`. Desktop and other platforms build the same vendored tree; only Android
targets take the changes below.

## Changes

1. `vendor/unrar/ulinks.cpp` — bionic has no `lutimes`; Android builds call `utimes` on symlink
   targets, other Unix targets still use `lutimes`.
2. `vendor/unrar/unicode.cpp` — `_ANDROID` uses `WideToUtf`/`UtfToWide` like `_APPLE` so path
   conversions do not depend on bionic's `mbsrtowcs`/`wcsrtombs` or `LC_CTYPE`.

## Archive paths

Keep the upstream `OpenArchiveDataEx::new` platform selection in sync with `unrar` 0.5.8's
`pathed/mod.rs`. The caller uses byte strings on Linux and NetBSD and wide strings on Android.
Treating a wide Android path as bytes truncates an absolute path at the first slash. Check
`opens_rar_by_absolute_installer_path` on Android when updating either crate.
