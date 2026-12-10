# Install, updates and platforms

The installer, game file and client updates, first start, release builds, Windows and macOS.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Installer (FFXIFullSetup_US)
- RAR5 SFX, 5 volumes. Contents: `FFXISetup.exe` (MFC bootstrapper), `PlayOnline/PlayOnlineViewer.msi`,
  `FINAL_FANTASY_XI/FINAL_FANTASY_XI.msi` + `data1..7.cab`, `redist/Directx_Jun2010`.
- FFXISetup.exe (Ghidra, FUN_00402a60/b10/be0): per checked box runs `DXSETUP.exe`, `msiexec /i` POL msi,
  `msiexec /i` FFXI msi. No other logic.
- FFXI msi: WiX, 61349 files, 7 external MSZIP cabs; game dir `INSTALLDIR\SquareEnix\FINAL FANTASY XI`.
  Custom actions are UI-only plus DISM DirectPlay and an optional config-tool launch.
- WiX smart-cabbing: identical files share one stream offset in a cab (several CFFILE rows, same
  offset+size). Verified: extractor failed on overlap until handled.
- Native install verified: 61349 files, 13.37 GiB, all MsiFileHash MD5s match, ~30 s.

## Game file updates (PlayOnline patch protocol; src/patch.rs) (2026-10-22)

Sources: the retail installer bundles PlayOnline (FFXISetup.exe runs PlayOnline/PlayOnlineViewer.msi: pol.exe,
polcore.dll, app.dll 1.18.0.0, extracted to ~/ffxi/lab/pol/bin). Its code sections are packed (Ghidra finds 6 / 45
functions), so the protocol facts come from Kuluu's reverse engineering of the self-updated viewer 1.18.15e
(github.com/jondwillis/kuluu-ffxi, ffxi-install / ffxi-pol; GPL-3.0: read as notes, not copied; their sources cite
polcore FUN_1003968a.. frames, FUN_10042805 / FUN_10042d91 coders, app FUN_101b68d4 host, FUN_1029c3a8 port). Not yet
checked against our decompile *(inferred until then: unpack polcore.dll 1.18.0.0 and confirm)*.
- Server: pc%03d.pol.com, port 53000 + title; FFXI is title 1: pc001.pol.com:53001, plain TCP, no login. Tags in
  every client frame: platform "W20\0", title "0001".
- Frame: u32 total length, MD5(frame[8..])[0..4], "POLP", u32 kind, body. Kinds: 1 hello (body: tags), 2 manifest
  (status byte 2 then .slc), 3 file request (offset, len <= 0x10000, tags, u32 path length + 1, path, NUL), 4 chunk
  (offset, len, extra, extra bytes, data), 5 reject, 6 close, 7 version (tags + a 0x40-byte version block; all zero
  asks for the current version, labelled "empty"), 8 version reply (release time, flags, label + client address in
  0x40 bytes, u32 length, version string).
- Manifest (the Viewer's patch.cfg): `file <path> {`, one line per version `stamp len sum md5 <stamp>/Direct/<path>
  .slc len [<stamp>/Indirect/<path>.olc len]`, `}`, until `end`; paths may hold spaces. Signature: length, bytes
  summed as signed 8-bit (wrapping i32), MD5 word 0 little-endian as i32.
- .slc: u32 bit count, LSB-first bits; flag 1 = copy (distance 16, length 8) from the output, 0 = literal byte. .olc
  against the previous version: 0 literal, 10 output copy, 11 copy from base at output position + i16 offset. A
  Direct download starts with a flag byte: 1 stored, 3 zlib, else .slc.
- Per file: newest matching version current = skip; older match with a delta at every later step and the deltas
  smaller than the whole file = apply them; else the whole file. Every step is checked against its signature.
- Ours (`vana-client update [--dry-run] [--code] [--connections N]`): data files only by default, since this client
  reads FFXiMain.dll at decompiled addresses; writes vana-update.cfg (the manifest applied), not the Viewer's
  patch.cfg / patch.ver.

## Windows in WinBoat: software GPU and Helios (2026-10-23)

- Without GPU passthrough the VM has only WARP ("Microsoft Basic Render Driver", Dx12, Cpu): unplayably slow even with
  the first-start software defaults (background halved, anisotropy 1; config software_gpu_seen).
- WinBoat's pre-release Helios paravirtual GPU (a Venus Vulkan driver in the guest, virglrenderer on the host):
  - Vulkan: mesa-helios 162130a's vulkan_virtio.dll faults (null read) in vn_get_wait_semaphore_counter on wgpu's first
    vkQueueSubmit: a VkSubmitInfo that waits on a binary semaphore (the swapchain acquire) and signals a timeline one
    carries a VkTimelineSemaphoreSubmitInfo with pWaitSemaphoreValues NULL (valid Vulkan; wgpu-hal semaphore_list.rs
    fills wait values only when a wait is a timeline). A 16-byte patch of the DLL (~/Projects/helios/vulkan-virtio-patch)
    fixes it; with it the client runs. Stock Helios still crashes.
  - DX12 (its vkd3d path, "Helios vGPU", Dx12, DiscreteGpu): the device is lost while wgpu creates its 2048-sampler
    shader-visible heap (DXGI 0x887A0005), about 1 s after creation.
- WGPU_BACKEND (vulkan, dx12, ...) picks the backend; the Windows build logs to %APPDATA%\vana-client\vana-client.log.

## Windows: the exe icon (2026-10-26)

- crates/vana-client/build.rs: for a Windows target only, windres (WINDRES, else x86_64-w64-mingw32-windres) turns
  assets/vana-client.rc (`1 ICON "vana-client.ico"`) into a COFF object linked into the binaries
  (cargo:rustc-link-arg-bins); a failing windres only warns. assets/vana-client.ico is icon-256.png at 16, 24, 32, 48,
  64, 128 and 256 px. Linux builds skip it.
- Checked: release/build-windows.sh builds; the exe's .rsrc holds 7 RT_ICON images and one RT_GROUP_ICON
  (~/ffxi/lab/scratch/mq2/pe_res.py). Not seen in Explorer / WinBoat yet.

## Windows: monitors of different scale, the modern UI's size, two debug-build panics (2026-10-31)

Tested on a real Windows 11 PC (DeepThought: DISPLAY1 2880x1800 at 200%, DISPLAY2 1920x1080 at 150%, DISPLAY12 and
DISPLAY13 at 100%; RX 6800 XT eGPU), MinGW cross builds, release and debug.

- The two crashes the user saw (2026-10-28) were egui `debug_assert!`s, so only debug builds (`cargo build` /
  `cargo run`) hit them; release builds never did:
  - "Texture modern/atlases/status_0@2x.png has size 2184x1776, but the maximum texture side is 2048": egui-winit
    passes the device's texture limit in its first RawInput only (`State::new(.., max_texture_side)`, taken by
    `RawInput::take`). The opening movie's frames take that input and drop it (logged on the box: "dropped by the
    opening"); egui then keeps its 2048 default. Ours now sets `raw.max_texture_side` every frame.
  - "Negative child size: [2346.4 -0.2]" on entering the world (Play): the modern chat window rounds its eased
    height to whole pixels, which with almost no rows fell a fraction under the chrome; the line area is clamped
    to 0 (and the kit slider's width too).
- winit 0.30.13 on Windows (event_loop.rs WM_DPICHANGED, runner.rs BufferedEvent):
  - It never answers WM_GETDPISCALEDSIZE, so Windows scales a dragged window linearly (its drag rectangle) and
    overrides the size ScaleFactorChanged asked for (1280x720 came out 637x357 from 200% to 100%). Ours subclasses
    the window (client/windpi.rs, SetWindowSubclass) and answers with the client size as it is plus the frame at the
    new DPI (AdjustWindowRectExForDpi; none for a borderless window).
  - During a drag it nudges the window back onto the monitor it is still mostly on, and the scale flipped back and
    forth (nine changes 100% <-> 150% in half a second, the window no longer following the pointer). Inside the
    move / size loop (WM_ENTERSIZEMOVE .. WM_EXITSIZEMOVE) ours puts the window at the rect Windows suggests after
    winit's handling, and at the loop's end restores the client size it began with if the scale changed.
  - A DPI change raised inside our handler (set_outer_position for the Config Monitor row, the start-up
    with_position) is buffered: winit reads the size writer at once (the linear size), SetWindowPos's that, and
    replays ScaleFactorChanged later with a fresh writer whose value it then applies. The Resized for the linear
    size is queued after it and arrived last: the surface took 1920x1080 while the window was 1280x720 (egui then
    drew only the top-left 1280x720 of the frame). Resized now takes `window.inner_size()`, not the event's.
  - ScaleFactorChanged keeps the configured resolution (the first-start window's size during first start), not
    the surface's, which by then can already be the changed one; nothing in full screen.
  - set_fullscreen(None) restores the window's placement on its old monitor, rescaled by DPI (2570 wide came back
    5140): moving a window to another monitor leaves full screen first, then moves it over a few frames later.
- A windowed start passed no position, so Windows opened it on the primary monitor whatever the Monitor row said
  (the user's "snaps back to the first one"): it now opens centred on the configured monitor.
- The modern UI ignored the monitor's scale: `zoom = (height / native) / 1080 * size` cancelled egui's native
  pixels per point. It is now `height / 1080 * size` and egui multiplies the scale in, so a 200% panel draws it twice
  as large (the user: the login form was too small to fill in on a 13-inch 200% panel). egui-winit stamps
  `window.scale_factor()` into every frame's input, so the size follows the window to another monitor. The login
  form, laid out on game-UI rects (its mouse on the same rects), grows by the scale too, up to 0.4 of the UI height,
  its top kept below the logo's "ONLINE" line. Monitors at 100% (the Linux desktop here) see no change.

## Updates: signed releases, pre-release order, manifest paths (ours, 2026-11-02)

- A client release is offered only with "<asset>.sig" beside its asset: the Ed25519 signature, by the release key,
  of "vana-client release\n<tag>\n<asset name>\n<asset SHA-256 hex>\n" (updater::signed_text), so a signed binary
  can't come back under a newer tag or as the other platform's. The download is checked before it replaces the
  running binary, and removed when it fails. The public half is release/signing-key.pub (built in); release/publish.sh
  signs with the private one (VANA_SIGNING_KEY or ~/.config/vana-client-release/signing.pem), checks it is that key,
  and refuses a binary that doesn't carry the public half. A newer release with no signature shows "<tag> is not
  signed; not offered" on the Update window's row; check failures are logged. Clients up to 1.0.2 check nothing.
- updater::newer: semver order, so "1.2.0-rc1" comes before "1.2.0" (pre-release parts numbers below words,
  numerically); a +build part is ignored. A pre-release tagged without GitHub's pre-release flag would still be
  "latest".
- patch::check_path: a manifest path (plain TCP from the patch server) must be relative, with no empty, "." or ".."
  part, no colon or control character, no part ending in a dot or space, no Windows device name; parse_manifest
  refuses the manifest otherwise. Writes go through no symbolic link or junction below the install folder (Rust's
  is_symlink: name-surrogate reparse tags, so OneDrive folders pass); the folder itself may be a link. None of the
  49,413 paths of the 30261006_0 manifest is refused.
- Not taken from the same batch: pinning game code files (.exe / .dll) against a list hashed from the patch server by
  a scheduled job: the client never runs them, and a missing list broke the first-start install.
- (2026-11-03) Code files are never written into the game folder: retail, Windower and Ashita run them from there,
  and the manifest and files come over plain TCP with MD5s only (corruption, not tampering). The client reads one of
  them, FFXiMain.dll, as data (dat/tables.rs: each table found by content and checked by its MD5). The updater keeps
  the current one in the data dir (dat::own_ffximain) and the client reads that copy, else the game folder's
  (dat::ffximain); the start-up check compares only that file with the stamped manifest. The other 18 code files of
  the 30261006_0 manifest (polboot.exe, FFXi.dll, FFXiResource.dll, the Config and PadConfig tools, xinputdll.dll,
  ImeUiDll*.dll) are the Viewer's.
- (2026-11-04, issue #23) One data-dir copy served every game folder: patching install A and pointing the client at B
  read B's DATs with A's tables. The copy is now per install, `<game folder>/vana-client/FFXiMain.dll`
  (dat::OWN_FFXIMAIN), beside the folder's vana-update.cfg; nothing loads code from that folder. A folder with no
  copy reads its FFXiMain.dll, and the start-up check offers the update when that one is behind. At start
  (patch::adopt_old_ffximain) an old data-dir copy moves to the current folder when it is the FFXiMain.dll that
  folder's stamped manifest wants (length, then the signature); otherwise it stays for the folder it belongs to.

## The Linux menu copy kept current (ours, 2026-11-04, issue #24)

- client/desktop.rs: the menu and desktop entries start the copy at data dir `vana-client`. settle() put it there only
  when it was missing, and the updater replaces the running binary, so a newer build run (or updated) from elsewhere
  never reached what the menu starts. The copy's version is now recorded beside it (`vana-client.version`); at start a
  newer running build replaces it (updater::newer order; a copy with no recorded version predates them and is older).
  The copy itself running records its version (it may have been updated in place). A symbolic link there is left
  alone. Seen with a 1.0.4-marked copy under a scratch XDG_DATA_HOME: replaced by the 1.0.5 build, version written.

## Change notes after a client update (ours, 2026-11-06)

- Not retail. When Update installs a newer vana-client (client/updater.rs), it asks GitHub for the releases
  (`/releases?per_page=50`; VANA_RELEASES_API for a mock) and keeps the notes of every release after the running
  version up to the installed one, newest first, drafts and pre-releases left out, in whats-new.json (the data dir, or
  beside an FFXI_CONFIG copy). A failed fetch keeps nothing and shows nothing.
- At start (client/notes.rs pending): a file for this version opens the "What's New" window over the title menu once;
  one for a newer version stays (the restart did not take); an older one goes. Closing it removes the file.
- Without a file (a manual download, or an update by a build from before the notes, whose updater keeps none), config
  `notes_seen` decides: a client newer than it asks GitHub for the notes since in the background and shows them the
  same way; a config without the field (from before the notes) gets this version's notes alone; a new config starts
  at the running version. Closing the window, or an answer with no notes, sets it to the running version; a failed
  ask leaves it for the next start. Test drives ask only with FFXI_NOTES_CHECK (or FFXI_UPDATE_CHECK).
- The notes are each release's Markdown (pulldown-cmark): a heading per release (its version and date; a body's
  leading heading that names the version is left out), headings, paragraphs, nested lists, bold, inline code, code
  blocks and tables. Classic: the game's frame and title strip, the game font with in-line colours (bold `1e 01`,
  code `1e 02`), the list scroll bar, OK. Modern: the pack's frame, Fira Sans with the strong face and mono, a thin
  bar. Up / Down, Page Up / Page Down (Space), Home / End and the wheel scroll; Enter or Escape closes, as does OK.

## The Update button on the login form (ours, 2026-11-09)

- The Update button (client/updater.rs's window) moves from the title (above Select Character) to the login form:
  at the right end of Remember password's row, opposite Two-factor, while something is out of date. The title comes
  only after a login and the character list, which an outdated client may not get through (LSB's xiloader 3.0 lobby
  drops a 2.2 client's plain links), so its button could never be reached when it mattered most.
- login_window focus n+5 (after Two-factor): Right from the box, Left back, Down to Exit, Up to the last field, Tab
  after Two-factor; hover and click as the other buttons. The help line "Update the game files or vana-client.". The
  form takes no input while the window is up, and the window's help line replaces the form's.
- The form is wide enough for the box's caption and Update side by side (380 design px, or more for a wider caption;
  440 with the game font), whether or not Update shows, so nothing moves when it appears.
- The title's keytophd Update button (render/screens.rs update_button and its backing) is gone with it.

## The Windows release built with MSVC on GitHub (2026-11-11)

- Issue #229: Microsoft Defender flagged the 1.0.11 Windows exe as a trojan (2 of 70 engines on VirusTotal); a false
  positive. The exe was a MinGW cross build (release/build-windows.sh) without an Authenticode signature (our Ed25519
  signature is only for the in-app updater). MinGW-built Rust binaries draw these machine-learning detections more
  often than MSVC ones *(inf: widely reported, not measured here)*.
- release-builds.yml now has a Windows job (windows-latest, x86_64-pc-windows-msvc, dist profile, RUSTFLAGS
  x86-64-v2 and +crt-static since RUSTFLAGS replaces .cargo/config.toml's): it checks with llvm-objdump that the exe
  imports no vcruntime / msvcp / api-ms-win-crt DLL, runs `--version` and uploads vana-client-windows-x86_64.exe.
  release/fetch-ci-builds.sh downloads it with the others; release/publish.sh still requires it. ci.yml is unchanged:
  its Windows job only lints and tests (its release build was dropped for time and stays dropped).
- release/build-windows.sh stays for local MinGW test builds, written as vana-client-windows-x86_64-mingw.exe so
  release/publish.sh never ships one.
- Left: an Authenticode signature (Azure Trusted Signing or SignPath), the real fix for unsigned-binary detections.

## First start: UI sizes from the screen's EDID (ours, 2026-11-10)

Issue lenonk/vana-client#97: a small screen started with menus too small to reach Settings, which only opens after
logging in.

- On a first start (no config file, not one that failed to read: `Config::first_start`, never saved), once the window exists, client/screen.rs
  reads the monitor's physical size and picks retail's Menu Size (tool 0037 / 0038) and the modern Interface Size
  (`modern_scale`), then saves the config. A config that exists is never touched.
- EDID base block: bytes 0..8 the header (00 FF FF FF FF FF FF 00); bytes 21 / 22 the maximum image size in cm (one of
  them 0: an aspect ratio, no size); the first detailed timing at 54..72 (pixel clock at 54..56, 0 for none) gives the
  active pixels (h = 56 | (58 >> 4) << 8, v = 59 | (61 >> 4) << 8) and the image size in mm (h = 66 | (68 >> 4) << 8,
  v = 67 | (68 & 0xf) << 8). Ours takes the timing's mm, else the cm bytes, and needs 40 mm or more each way; the size
  turns with the monitor (a portrait panel shown landscape), and one whose shape is far from its resolution's
  (outside 0.75..1.33 of it) is not trusted.
- Where the EDID comes from: Linux, /sys/class/drm/card*-<connector>/edid of the connected connectors, the monitor's
  by name (Wayland outputs are named as connectors, HDMI-A-1; X11's drop HDMI's "-A"), else the one whose preferred
  resolution is the monitor's, else the only one (a name match must be at the monitor's resolution when another
  connector is: NVIDIA's X11 driver numbers outputs from 0, the kernel from 1, and two cards can share names); Windows, the EDID value of the monitor's registry key
  (HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY\<id>\<instance>\Device Parameters, from EnumDisplayDevicesW's device
  interface name for the monitor's \\.\DISPLAYn); macOS, CGDisplayScreenSize.
- The rule *(ours)*: the reference is a 24-inch 1080-line screen (299 mm tall), where 1:1 menus and 60 % read well.
  A smaller screen is seen from nearer, so its UI grows by g = sqrt(299 / height mm). Retail's menus get UI pixels of
  that size: f = 1080 / (lines * g) of the window, the nearest of Settings' Menu Size steps (95 %, 90 % ... down to 512
  lines), the window's from 97.5 % up. The modern layer: 60 * g over the system's scale (it follows that scale
  already), in steps of 5, never below 60 or above 150. Without an EDID size retail's menus follow the system's scale
  (f = 1 / scale) and the modern layer keeps 60.
- 2026-11-27, the modern layer on scaled desktops (lenonk/vana-client#394): the rule above kept 60 as the floor after
  dividing by the system's scale, and Interface Size stopped at 50, so a 200% desktop (a MacBook, a 4K screen at 300%)
  drew the layer at two or three times the share of the window a 100% one gets, its Settings windows too big to move
  apart, with no way down. Now the floor of 60 is applied before the scale: 60 * max(g, 1) / scale, in steps of 5,
  within Interface Size's range, which is 20 .. 150 (config::MODERN_SCALE; 20 is 60 at 300%). Without an EDID size
  it is 60 / scale. Nothing changes at 100%. The zoom is as before (height / 1080 * size, egui multiplying the
  monitor's scale in: "Windows: monitors of different scale ..." in MODLOG.md), and a config that exists is still
  never touched: its player picks a smaller size in Settings. Examples: a 14-inch 3024x1964 laptop at 200%, 40 %;
  a 27-inch 4K at 150%, 40 %; at 300%, 20 %; the 13-inch 1080p laptop at 125% stays 65 %.
- Examples: 24-inch 1080p 296 mm, unchanged; 32-inch 1440p 393 mm, menus 85 %, 60 %; 7-inch 1280x800 handheld, 75 %,
  105 %; 13-inch 1080p laptop, 75 %, 80 % (65 % at the system's 125 %); 27-inch 4K at 150 % in a 4K window, 55 %, 60 % (a first
  start's 1280x800 window stops at 65 %, its last step of 512 lines or more).
- Seen live on Linux (Wayland, four monitors): a new config opened on DP-1, a 32-inch 2560x1440 (698 x 393 mm by its
  EDID, found by name), and took Menu Size 1088x680 (85 % of the 1280x800 window) and Interface Size 60 %. Windows
  builds (checked with the GNU target) and macOS are not seen live yet.
- Not covered: a screen streamed to a phone or tablet shows the host's monitor, whose size says nothing of the phone.
- Menu Size is pixels, so it stays a step of the window: a new Resolution in Settings (not borderless at the desktop's
  size, 0034 = 3, which keeps the window) moves a Menu Size that is a step of the old window to the same step of the
  new one (the last there is, else the window's), and the page's size lists follow the new window. Before, a first
  start's 1088x680 (85 % of 1280x800) stretched over 2x in a 2560x1440 window, and Settings showed it as the window's.
  The steps are one list, config::ui_steps, for Settings and the first start.

## PlayOnline patch client: what the Viewer does beyond the frames (src/patch.rs) (2026-11-15)

Queue row 148, the "Not yet" of "Game file updates (PlayOnline patch protocol; src/patch.rs)" (2026-10-22): the
protocol facts there were Kuluu's notes, not checked against a decompile. Read now from the Viewer installed here
(self-updated, PlayOnlineViewer/viewer/com): **app.dll, file version 1.18.13**, holds the patch client the live
server talks to (state machine FUN_10018bca, 2,643 decompiled lines; its state is at +0x466a4c, its pass at
+0x466a50). **polcore.dll 1.18.12** holds an older copy of the same machine (FUN_1002d22e, state +0x469a4c) with no
zlib and a size-only file check; it is not the one that runs. Addresses below are app.dll's unless marked
*polcore*. Live checks are against pc001.pol.com:53001 on 2026-11-15 (read-only requests).

Confirmed as the 2026-10-22 entry had them: the frame (length, MD5 word, "POLP", kind; builders FUN_10017535 hello,
FUN_100175cd file request, FUN_100176fa version; checks FUN_10017759 / FUN_10017827 -> -0x48a), the tags, the
manifest reply (status byte 2 at +0x10, else -0x482; the frame's MD5 word is checked over the whole stream, -0x48a),
the chunk layout (+0x10 offset, +0x14 length, +0x18 extra length, extra = the path echoed back, then data), the
signature (worker op 0x10: signed byte sum, MD5 word 0, length), the download flag byte (state 0x5df: 1 stored,
3 zlib, else `.slc`; live: every Direct file sampled starts 03 78 9c), `.slc` (*polcore* FUN_1003d8a5: flag bit,
then u16 distance + u8 length, or a literal byte) and `.olc` (*polcore* FUN_1003de31: 0 literal, 10 output copy,
11 copy from the base at output position + i16). Paths with spaces: FUN_10027b95 protects the spaces of a `file`
line's name and of the last path component before `.slc` / `.olc`, so they are read as ours reads them (polcore's
older lexer split them).

**The version check (states 0x26a .. 0x26e).**
- The 0x40-byte block is the version in patch.ver (+0x446348; blank without the file), not always zero. Live: a
  blank block is answered with the label "empty", a version-shaped one ("30261006_0", also "99999999_9") with
  "registered", anything else with "unknown".
- "unknown" ends the update with -0x48f and deletes patch.ver (states 0x26c / 0x26d), so the next run asks blank.
- The reply's 0x40-byte field holds more strings after the label (FUN_10021fe3 steps over a NUL): the host to
  download from, which retail resolves and, when it resolves, uses for every later connection (FUN_100220a0 ->
  DAT_109bf6a0, read at the connect, 0x100225e4), then a number only titles 0 and 1000 (the Viewer itself) pass on.
  Live: the host is the address pc001.pol.com resolves to, the number "0".
- Nothing to fetch (state 0x26e): the server's string and the applied one are as long, and the server's is not
  the newer by FUN_10017f3a (base 37: digits, A-Z = 10..35, `_` skipped, any other character 0, stops at a space).
- Any other tags than "W20\0" "0001" are answered with frame 5 (live: W10, WIN, PS2, X36, title "FFXI").

**The passes.** 100 the version check; 200 the manifest and the check of every file (sizes summed, a work list
written as patch2.cfg, state 0x834..0x83d); 300 the downloads, read back from patch2.cfg; 400 the renames; 500
done. The manifest is fetched as patch.cfg.tmp1, decoded to patch.cfg.tmp2, renamed to patch.cfg, and patch.ver is
deleted right after (state 0x2cf); it is written again (encrypted with a registry key, 0x120 bytes) only when a
pass ends with nothing left to do (state 0x6a4..0x6a9).
- With a version applied, a file whose newest line is not newer than it (FUN_10017f3a on the line's stamp) is not
  read at all, in pass 200 (state 0x385) and in pass 400 (state 1000).
- Else the signature of `<name>.tmp2` is taken, then the file's (states 0x387 .. 0x389). The last line that
  matches all three numbers decides (state 0x44c): the newest = current; an older one = the deltas after it when
  a version is applied, every later line has one and their sum is smaller than the newest whole file, else the
  whole file. No local file: the whole file, except in an `option` block, where it is left out (state 0x4b0).
- A `.tmp2` that matches no line is deleted and the file checked again ("illegal tmp2 file rollback", 0x44d).
- A download goes to `<name>.tmp`, is decoded to `<name>.tmp2` and checked against the newest line (-0x48c, the
  `.tmp2` deleted). A delta goes to `.tmp`, is applied to the file (or to the `.tmp2` when that was the match,
  state 0x649) into `.tmp3`, which becomes `.tmp2`, checked against its own line (-0x48d).
- Pass 400 renames every `.tmp2` over its file. So the game's files stay as they were until everything is
  fetched, and a stopped update is picked up from the `.tmp2` files.
- Before each file of pass 300, when the last request is more than 60 s old (FUN_10021f15), a version frame
  goes out and its reply is awaited (states 2000 / 0x7d1).
- Requests are 0x10000 bytes at most; a longer chunk is -0x489. A reply later than the caller's timeout
  (+0x777a48, 0 = none) reconnects and asks again up to the caller's retry count (+0x777a4c), then -0x489.
- Manifest blocks (first word in lower case, FUN_10027abc): `reset {`, `reset2 {`, `select {`, `option {` around
  `file` blocks, `end`. A replaced `reset` file ends the run with result 2 and a `reset2` one with 4 (the Viewer
  restarts), the first `reset2` name of each block listed in patch.rst. FFXI's manifest has none: 49,427 `file`
  blocks, 5,538 lines with a delta, 20 lines with spaces in a path.
- A name holding `__XXX__` is left out unless XXX is the caller's three-letter code, which is then cut from the
  name (FUN_10021a5c / FUN_10021af3). FFXI's manifest has no such name.

**Ours now.**
- `Session::version` sends the version applied here (the newest stamp in vana-update.cfg); the reply's host is
  kept (`ServerVersion::host`) and the manifest and file connections go there (`Session::connect_to`), falling
  back to pc001.pol.com when it does not resolve.
- `behind` uses retail's test (`up_to_date`, `stamp_num`). `plan` skips files with no line newer than the
  applied version (`check`), reads `<name>.tmp2` first, takes deltas only with a version applied, leaves a
  missing `option` file out, and lists `.tmp2` files that match nothing for `apply` to delete.
  `vana-client update --full` asks blank and reads every file, as retail does without its patch.ver.
- `apply` stages every file as `<name>.tmp2` (through `<name>.tmp`), then renames them all, then writes the
  stamp. A staged current version (`Action::Staged`) only moves; a staged older one is the delta base
  (`Action::StagedDeltas`). Connections open at the first file to fetch.
- Keep-alive after 60 s without a request; a chunk longer than 64 KiB is refused; manifest blocks parsed
  (`Attr`).
- Live: `update --dry-run` is answered "registered" and finds 49,427 files current; a scratch folder holding
  ROM/21/40.DAT one version back, ROM/24/48.DAT two versions back, a staged old ROM/82/64.DAT beside a wrong
  file, and no patch.sin came out matching the manifest (deltas in one and two steps, a whole file).
- Not retail: an "unknown" answer is followed by a blank check in the same run, and vana-update.cfg is kept (it is
  also what FFXiMain.dll is matched against), so a stopped run still takes deltas. FFXiMain.dll is read past the
  version skip, and the start-up check offers an update, while the copy the client reads lags (`code_lags`): it
  misses the stamped manifest (a `--data-only` run, an install patched before the copy existed), or the Viewer
  patched the folder past the stamp and our copy differs from the folder's. Retail keeps no such copy. No patch.cfg /
  patch2.cfg / patch.ver / patch.rst files: the manifest and the work list stay in memory, and nothing of this client
  restarts on a `reset` file (the count is logged). Several download connections where retail has one. No caller
  timeout or retry count: 120 s socket timeouts end the run.
- A back copy longer than its distance repeats the bytes in ours; retail copies with memmove (*polcore*
  FUN_10056d30), which would read bytes not written yet. None of the 626,851 copies in the live manifest stream is
  one, and every result is checked against its signature.
- Open: the `__XXX__` name code (the caller's value is not known; such names are not filtered), and the free-space
  check (pass 200 sums the largest version of every file to change at +0x466a68 and state 0x76d reads the free
  space into +0x466a60; the comparison is in the caller, not read).

## PlayOnline: the Viewer's version check and update, patch.ver, the 2026-09-28 Viewer rebuild (2026-11-16)

Addresses are the rebuilt Viewer's (polcore.dll 3c07c1a3, app.dll 97f99a0a) unless marked 1.18.15e.

- The rebuild: polcore.dll and app.dll built 2026-09-28 with another compiler, no POL1 packer, code-signed; FileVersion
  still 1.18.12 / 1.18.13 (version.dat "1.18.15f", for show only). Its polcore, driven through its function table as
  app.dll drives it against a mock chat / profile server, sends the same 22 chat lines and profile frames as 1.18.15e
  (member login 4/7, both ChangeMyStatus, 4/6, 0/9, 1/3) and makes the same authCode (table 0x3a8) from the same
  inputs: net/pol needed no change for it.
- app.dll's sign-in uses the same polcore transactions, order and arguments as 1.18.15e: the login state machine
  FUN_1013fb5c (1.18.15e FUN_101aacd4) differs only by compiler. Its LoadMyStatus success handler (vtable 0x104bac48
  slot 4, 0x102df51e; 1.18.15e 0x10040650) queues Get Friend List 2/3, Get Handle List 0/9, Get Chr List 1/3 and Get Grp
  List 7/c (polcore table 0xa3/0xa4, 0xab/0xac, 0xaf/0xb0, 0x17f/0x180); the content window task (FUN_102e3194) then
  sends ChangeMyStatus (handle, -2, 1, 2, 0, -2). 2/3 and 7/c have no body (header only).
- The Viewer's version check: app.dll's start-up flow runs it at step 8 (FUN_10149792(1000) -> FUN_1014d934), before
  the sign-in (step 0x23, CLoginConnectionPolFrame), and the reconnect flow at step 5 (CReconnectionVersionCheck,
  FUN_1012de94 / FUN_10131a26, "Checking PlayOnline Viewer version..." 0x5670).
  - Server: env.dat's PATCH_SERVER_DOMAIN (decrypted by polcore table 0x400): pt008.pol.com; port 53000 + title, the
    Viewer's title 1000: TCP 54000 (FUN_1001795d).
  - Request: frame kind 7, 0x58 bytes: `58000000 <MD5(frame[8..])[0..4]> "POLP" 07000000 "W20\0" "1000" <0x40-byte
    version block>`. The reconnect check sends the block zero; the start-up check puts the local version string in it.
    The platform tag comes from {"W20", "DWJ", "W2U", "DWU"} (0x104be4d4, FUN_102fb06e; "W20" on a US install,
    *inferred*). Nothing of the member goes with it.
  - Reply: kind 8, the same layout the FFXI check reads (+0x58 u32 length, +0x5c the version string); a label
    "unknown" at +0x18 fails the start-up check (0xfffffb71).
  - Decision (FUN_10017ec7 / FUN_10017f3a): current only when the local string is as long as the server's and its
    value (polcore FUN_10048560: base 37 to the first NUL or space, '0'..'9' 0..9, 'A'..'Z' 10..35, '_' skipped, any
    other character a 0 digit, 64-bit) is not lower. Else string 0x36c5 "Please update %s in order to proceed." and the
    update steps; a failed connection is 0x5654 "Network Connection Error"; the reconnect flow disconnects and ends
    with 0x5a19.
  - The local version: the Viewer folder's patch.ver, decrypted by polcore table 0x493 (FUN_10045410(in, out, 0x100,
    1000)) with the key in registry SOFTWARE\PlayOnlineUS\Interface value "1000" (value names are the title as %04d);
    20261022_0 after the 2026-11-16 update, the same as patch.cfg's newest stamp.
- The game's patch.ver decrypts the same way with title 1 (Interface "0001"): 30261102_0 for the November update, the
  version the client already sends in 0x26 (from the applied manifest). FFXiMain copies the string with its 4 bytes
  after the NUL (stale bytes, e.g. "LAUD" ff); the lobby takes zeros there.
- Seen 2026-11-16: with the Viewer folder's install not yet updated, ffxi00.pol.com closed the view link right after
  0x26 three times (no reply, no 0x04), though chat and profile had answered every step. After the Viewer was updated
  and a sign-in made with it, the same client's 0x26 was answered. The cause is not known *(inferred: something the
  server keeps for the member or the address)*.
- The Viewer's update (app.dll sqPatchMain FUN_10018bca, unchanged since 1.18.15e), one pass on the same service, every
  frame tagged "W20\0" "1000", no login: mode 100 version (kind 7 with the local version in the block), 200 prepare
  (kind 1 hello, kind 2 manifest, saved as the folder's patch.cfg; the to-do list in patch2.cfg), 300 download (kind 3
  / 4 as for the game: whole files or .olc chains, staged as `<p>.tmp2`, each checked), 400 install (renames, then
  patch.ver with the server's version under table 0x492, then patch.rst). Paths are relative to the Viewer folder.
  - The manifest wraps file blocks in attribute blocks (line parser FUN_1002823c): `Reset2 {` (0x80, in use: renamed
    at the next start through patch.ini and util\startpol.exe /REPLACEPOLEXE), `Option {` (0x40, only when the file
    is there: EU/option.bin, EU/env.dat, patchfiles/PlayOnlineViewer/viewer/com/{app,appEU,polcore,polcoreEU}.dll),
    `Reset {` (2, a Windows restart), `Select {` (4). A path with `__XYZ__` is kept only for platform XYZ, the
    marker taken out (FUN_10021a5c / FUN_10021af3).
  - app.dll and polcore.dll are fetched only as the patchfiles/ copies; pol.exe copies them into viewer\com at its
    next start (FUN_0042bbf0 / FUN_00425220) *(inferred: the copy)*.
  - Size, 20261022_0: 486 files, 255.8 MB installed, 209.8 MB of .slc (204.1 without the Option files); the last
    step 14 files, 8.3 MB.
- patch.ver (net/pol/patchver.rs): the *5-chain cipher of the authCode (polcore 1.18.00n FUN_100081b0: FUN_10007f30's
  schedule, FUN_10008100 = blocks then the {length, checksum} tag), 0x120 bytes = 0x118 of data and the tag. The data
  is zero but for the version string at +0x18. The key (FUN_10048410): the registry value's bytes summed into 8 lanes
  (FUN_10048330) plus the title as a 64-bit add (FUN_10048200); with no value, or when it does not open the file, the
  title alone. Checked 2026-11-16: the Wine install's two files read as above, and files written with the title's
  key are read by polcore's table 0x493 for both titles.
- Ours: the Update window's PlayOnline Viewer row (for a player with a PlayOnline log-in) runs the Viewer's update
  into config::viewer_dir (patch.rs VIEWER: every file written at its path, code included, never run; an absent
  Option file left away; staged and renamed as the game's files are; no patch.ini or patch.rst), then our stamp and
  patch.ver last. The row's check asks with the local version (the start-up form); a PlayOnline log-in first runs
  the reconnect form (a blank block, 15 s to connect, 30 s to answer) against that patch.ver; out of date or
  missing, or no answer, stops it before the sign-in with the Viewer's strings 0x36c5 / 0x5654. The game's update
  writes no patch.ver: its code files stay behind, so a real install's patch.ver must keep telling the Viewer to
  patch them. The game's applied version is the newer of our stamp's and a patch.ver the Viewer wrote (installer
  key "0"). The sign-in sends 2/3 and 7/c where app.dll does, the replies read past
  (ReplyBody::Sized, the length in the reply header) and a failure only logged. A lobby hang-up on 0x26 says to sign
  in once with the PlayOnline Viewer.
