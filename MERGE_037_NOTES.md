# MERGE 0.3.7 notes (rel-0.3.7: rel-0.3.5 + 0.3.6 fixes + thor-itemscan2, then `git merge --no-commit thor6`)

Not committed, not pushed. Conflicts resolved in thor.rs (2), thor_focus.rs (2), thor_logic.rs (3), thor_ui.rs (13).
mod.rs (split_log hook) and textcmd.rs (one-expression `note_chat_gate` hook) auto-merged unchanged from thor6.

## GM: what each side meant, and the decision
- rel-0.3.5's "GM" bottom tab (id 6) was a placeholder: `draw` fell through to `_ => "coming soon"`, and its
  redraw hash shared the Wiki arm (quest titles). Nothing else used it. (The itemscan notes call it "a web page";
  in code it is only the placeholder.)
- THOR6's GM page (job: "replaces the placeholder GM tab") takes that id 6 slot. Decision: THOR6's GM page
  replaces the placeholder outright; there was nothing to keep.
- Tab id clash: rel-0.3.5 put Chat at id 7 (`CHAT_TAB`); THOR6 put Camps at id 7. Chat keeps 7 (all of
  0.3.5's Chat code, tests and focus use `CHAT_TAB`); Camps moves to a new id 8.
  `thor_logic`: `TAB_COUNT = 9`, `GM_TAB = 6`, `CHAT_TAB = 7`, `CAMPS_TAB = 8`. Every THOR6 literal 6/7 that meant
  a tab now uses the constants (thor_page `finish_ask` targets, thor_focus widgets, thor_ui draw/scroll/Tab act,
  thor.rs hash).

## Bottom row
- `BOTTOM_TABS = [4, CHAT_TAB, 5, GM_TAB, CAMPS_TAB]`: Keyboard, Chat, Wiki, GM, Camps (0.3.5's order, Camps
  appended). `TABS` labels has 9 entries indexed by id. L1/R1 keep 0.3.5's `step_frame` (top row then bottom row,
  wrapping), which now includes Camps; THOR6's `TAB_COUNT - 1` wrap was dropped in favour of it.
- Menu fallback: a bar now needs each tab of the fuller bar at least one target wide. With five bottom tabs the
  fallback condition is `lw < target * 5` (was `* 4`). Only panels between 4 and 5 targets wide change (they get
  the Menu instead of sub-7 mm bottom tabs).
- Focus test `tabs_move_along_the_bar`: bottom row Right steps 4 → 7 → 5 → 6 → 8, no wrap past Camps.

## Other combined hunks (both sides kept)
- `Kind` / `Wid`: 0.3.5's chat/chip variants plus THOR6's `Gm`, `Camp`, `Spot`, `Pick`. `wid_bits` keeps 0.3.5's
  `<< 16` scheme (ChatLine is u16); THOR6's ids became 32..35 `<< 16` (Spot: `34 << 16 | slot << 8 | sub`).
- Model fields / init / stamp: union.
- `scroll_by`: GM/Camps pixel scroll first (tab GM_TAB or CAMPS_TAB with no press or a List press), then
  itemscan's `drag_items` (Items fling in pixels) and the chat drag unchanged. The fling only starts on Items
  and Chat, so GM/Camps are not flung (as itemscan noted).
- `act(Kind::Tab)`: 0.3.5's `hits_stale`, `stop_fling`, chip/swipe cleanup, plus THOR6's `keep_ask` when leaving
  Keyboard and the Camps refresh when Camps opens.
- `act(Kind::Channel)`: `hits_stale` plus THOR6's prompt close / `restore_chat_word`.
- `backspace`: `forget_bare` then THOR6's prompt backspace.
- `enter`: THOR6's prompt finish first (a prompt is modal on the Keyboard tab), then 0.3.5's Chat Find close,
  wiki search, tell, line Enter.
- thor.rs frame: THOR6's `ensure_band` / `flush_camp` / `pull_inbox` before 0.3.5's
  `pending = touch_pending() || ime_pending()`. Hash: Chat arm (0.3.5), Wiki arm, GM arm (target name), others
  `_ => h` (Camps redraws through `model.stamp()`).

## New glue: Android keyboard vs GM/Camps prompts
THOR6 opens its name/id/camp-name prompts on the Keyboard tab (`open_ask` sets tab 4) and types them on the
companion keys. 0.3.5's Android keyboard mode replaces those keys with a Java EditText whose lines go to the chat
line, so a prompt typed there would have been sent as chat. While a prompt is open the Keyboard tab now draws the
companion keys even in Android mode (`keyboard_page`), the EditText is hidden (`take_ime`) and Android lines are
refused (`ime_page_up`, Java keeps the text in its box), and the pad focus graph gets the companion keys
(`FocusIn.android` is false while a prompt is open). When the prompt closes, the Android page comes back.
Opening a prompt (`open_ask`) and finishing it (`enter`) change the page, so both now set `hits_stale`
(0.3.4's rule: later taps in the batch must not hit the old page).
- Right-stick paging on GM/Camps uses `GM_TAB | CAMPS_TAB` (THOR6's `6 | 7` would have shadowed Chat's
  stick paging; caught by `a_released_stick_pages_again_on_the_next_flick`).
- Test `shoulders_follow_the_bars_and_can_leave_chat` updated: GM R1 is Camps, Camps R1 wraps to Map,
  Map L1 is Camps.

## Uncertain / worth a device check
- THOR6 751cb15c holds the GM/camp send queue while the chat line is open ("Waiting: chat line open"). 0.3.5's
  channel buttons, chips and the Android box open the chat line (`world.typing = true`), so after using the
  Keyboard/Chat tab a GM or Camps press waits until the player sends or closes the line. Kept as THOR6 designed.
- Quick chips stay visible above the keys while a GM/Camps prompt is open; a chip tap still goes to the chat line,
  not the prompt.
- Bottom labels at one fifth of the width: drawn with the existing `key_face` fitting; check "Keyboard" on device.

## Rules
MAP_SPAN (48, 512) and `dot_shown`'s NM rule untouched. No upstream file changed beyond THOR6's two hooks.

## Checks
- `source ~/src/vana-thor-tools/env.sh && cargo ndk -t arm64-v8a check -p vana-client --tests`: finished, no
  errors (warnings only, all pre-existing kinds, e.g. THOR6's unused `paced`).
- Host: `cargo test -p vana-client --lib --no-default-features thor` (stub pkg-config, Android env unset):
  213 passed, 0 failed (thor_ui 126, thor_chat 23, thor_logic 25, thor_page 15, thor_focus 12, plus thor.rs).
