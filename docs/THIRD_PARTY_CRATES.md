# Rust crates in the Android build

The Rust crates compiled into the vana-thor APK (`libvana_client.so`), with the licence each crate declares
in its `Cargo.toml`. Where a crate offers a choice (`MIT OR Apache-2.0`), vana-thor uses it under any one of
them. The full licence texts are in [licenses/RUST-CRATES.txt](../licenses/RUST-CRATES.txt), which the APK
carries under `assets/licenses/`.

Both files are generated offline from `Cargo.lock` by `python3 tools/gen_crate_licenses.py` (after
`cargo fetch --target aarch64-linux-android`), which keeps the normal and build dependencies reachable from
`vana-client` (dev-dependencies left out). Run it again after a dependency change.

Four crates are patched copies: `winit` and `unrar_sys` are vendored under `patches/`, and `gpu-allocator`
and `cpal` come from forks pinned in the workspace `Cargo.toml`. `unrar_sys` builds RARLAB's UnRAR source,
which is under the UnRAR licence (`patches/unrar_sys/vendor/unrar/license.txt`): it may be used to extract
RAR archives but not to re-create the RAR compression algorithm.

`epaint_default_fonts` embeds egui's fallback fonts: Ubuntu Light (Ubuntu Font Licence 1.0), Noto Emoji (SIL
OFL 1.1), Hack (MIT plus the Bitstream Vera licence) and a subset of emoji-icon-font (MIT).

460 crates.

| Crate | Version | Licence | Source |
|---|---|---|---|
| [ab_glyph](https://github.com/alexheretic/ab-glyph) | 0.2.32 | Apache-2.0 | crates.io |
| [ab_glyph_rasterizer](https://github.com/alexheretic/ab-glyph) | 0.1.10 | Apache-2.0 | crates.io |
| [accesskit](https://github.com/AccessKit/accesskit) | 0.25.1 | MIT OR Apache-2.0 | crates.io |
| [adler2](https://github.com/oyvindln/adler2) | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | crates.io |
| [ahash](https://github.com/tkaitchuck/ahash) | 0.8.12 | MIT OR Apache-2.0 | crates.io |
| [aho-corasick](https://github.com/BurntSushi/aho-corasick) | 1.1.5 | Unlicense OR MIT | crates.io |
| [allocator-api2](https://github.com/zakarumych/allocator-api2) | 0.2.21 | MIT OR Apache-2.0 | crates.io |
| [android-activity](https://github.com/rust-mobile/android-activity) | 0.6.1 | MIT OR Apache-2.0 | crates.io |
| [android-properties](https://github.com/miklelappo/android-properties) | 0.2.2 | MIT | crates.io |
| [android_log-sys](https://github.com/rust-mobile/android_log-sys-rs) | 0.3.2 | MIT OR Apache-2.0 | crates.io |
| [android_system_properties](https://github.com/nical/android_system_properties) | 0.1.6 | MIT OR Apache-2.0 | crates.io |
| [anstream](https://github.com/rust-cli/anstyle.git) | 1.0.0 | MIT OR Apache-2.0 | crates.io |
| [anstyle](https://github.com/rust-cli/anstyle.git) | 1.0.14 | MIT OR Apache-2.0 | crates.io |
| [anstyle-parse](https://github.com/rust-cli/anstyle.git) | 1.0.0 | MIT OR Apache-2.0 | crates.io |
| [anstyle-query](https://github.com/rust-cli/anstyle.git) | 1.1.5 | MIT OR Apache-2.0 | crates.io |
| [anyhow](https://github.com/dtolnay/anyhow) | 1.0.104 | MIT OR Apache-2.0 | crates.io |
| [anymap3](https://github.com/reivilibre/anymap3) | 1.1.0 | BlueOak-1.0.0 OR MIT OR Apache-2.0 | crates.io |
| [arc-swap](https://github.com/vorner/arc-swap) | 1.9.5 | MIT OR Apache-2.0 | crates.io |
| [array-init](https://github.com/Manishearth/array-init/) | 2.1.0 | MIT OR Apache-2.0 | crates.io |
| [arrayvec](https://github.com/bluss/arrayvec) | 0.7.8 | MIT OR Apache-2.0 | crates.io |
| [ash](https://github.com/ash-rs/ash) | 0.38.0+1.3.281 | MIT OR Apache-2.0 | crates.io |
| [assert_cfg](https://github.com/rodrimati1992/assert_cfg/) | 0.1.0 | Zlib | crates.io |
| [async-compression](https://github.com/Nullus157/async-compression) | 0.4.56 | MIT OR Apache-2.0 | crates.io |
| [async-stream](https://github.com/tokio-rs/async-stream) | 0.3.6 | MIT | crates.io |
| [async-stream-impl](https://github.com/tokio-rs/async-stream) | 0.3.6 | MIT | crates.io |
| [async-trait](https://github.com/dtolnay/async-trait) | 0.1.92 | MIT OR Apache-2.0 | crates.io |
| [atoi](https://github.com/pacman82/atoi-rs) | 3.1.1 | MIT | crates.io |
| [atomic-waker](https://github.com/smol-rs/atomic-waker) | 1.1.2 | Apache-2.0 OR MIT | crates.io |
| [autocfg](https://github.com/cuviper/autocfg) | 1.5.1 | Apache-2.0 OR MIT | crates.io |
| [aws-lc-rs](https://github.com/aws/aws-lc-rs) | 1.20.0 | ISC AND (Apache-2.0 OR ISC) | crates.io |
| [aws-lc-sys](https://github.com/aws/aws-lc-rs) | 0.48.0 | ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) | crates.io |
| [axum](https://github.com/tokio-rs/axum) | 0.8.9 | MIT | crates.io |
| [axum-core](https://github.com/tokio-rs/axum) | 0.5.6 | MIT | crates.io |
| [axum-extra](https://github.com/tokio-rs/axum) | 0.12.7 | MIT | crates.io |
| [backon](https://github.com/Xuanwo/backon) | 1.7.1 | Apache-2.0 | crates.io |
| [base64](https://github.com/marshallpierce/rust-base64) | 0.23.1 | MIT OR Apache-2.0 | crates.io |
| [bit-set](https://github.com/contain-rs/bit-set) | 0.10.0 | Apache-2.0 OR MIT | crates.io |
| [bit-vec](https://github.com/contain-rs/bit-vec) | 0.9.1 | Apache-2.0 OR MIT | crates.io |
| [bitflags](https://github.com/bitflags/bitflags) | 1.3.2 | MIT/Apache-2.0 | crates.io |
| [bitflags](https://github.com/bitflags/bitflags) | 2.13.2 | MIT OR Apache-2.0 | crates.io |
| [bitvec](https://github.com/bitvecto-rs/bitvec) | 1.1.1 | MIT | crates.io |
| [block-buffer](https://github.com/RustCrypto/utils) | 0.12.1 | MIT OR Apache-2.0 | crates.io |
| [bs58](https://github.com/Nullus157/bs58-rs) | 0.5.1 | MIT/Apache-2.0 | crates.io |
| [bstr](https://github.com/BurntSushi/bstr) | 1.13.1 | MIT OR Apache-2.0 | crates.io |
| [bytemuck](https://github.com/Lokathor/bytemuck) | 1.25.2 | Zlib OR Apache-2.0 OR MIT | crates.io |
| [bytemuck_derive](https://github.com/Lokathor/bytemuck) | 1.12.1 | Zlib OR Apache-2.0 OR MIT | crates.io |
| [byteorder](https://github.com/BurntSushi/byteorder) | 1.5.0 | Unlicense OR MIT | crates.io |
| [bytes](https://github.com/tokio-rs/bytes) | 1.12.1 | MIT | crates.io |
| [cc](https://github.com/rust-lang/cc-rs) | 1.9.0 | MIT OR Apache-2.0 | crates.io |
| [cesu8](https://github.com/emk/cesu8-rs) | 1.1.0 | Apache-2.0/MIT | crates.io |
| [cfb](https://github.com/mdsteele/rust-cfb) | 0.14.0 | MIT | crates.io |
| [cfg-if](https://github.com/rust-lang/cfg-if) | 1.0.5 | MIT OR Apache-2.0 | crates.io |
| [cfg_aliases](https://github.com/katharostech/cfg_aliases) | 0.2.2 | MIT | crates.io |
| [chacha20](https://github.com/RustCrypto/stream-ciphers) | 0.10.2 | MIT OR Apache-2.0 | crates.io |
| [chardetng](https://github.com/hsivonen/chardetng) | 1.0.0 | Apache-2.0 OR MIT | crates.io |
| [chrono](https://github.com/chronotope/chrono) | 0.4.46 | MIT OR Apache-2.0 | crates.io |
| [clap](https://github.com/clap-rs/clap) | 4.6.7 | MIT OR Apache-2.0 | crates.io |
| [clap_builder](https://github.com/clap-rs/clap) | 4.6.7 | MIT OR Apache-2.0 | crates.io |
| [clap_derive](https://github.com/clap-rs/clap) | 4.6.7 | MIT OR Apache-2.0 | crates.io |
| [clap_lex](https://github.com/clap-rs/clap) | 1.1.1 | MIT OR Apache-2.0 | crates.io |
| [cmake](https://github.com/rust-lang/cmake-rs) | 0.1.58 | MIT OR Apache-2.0 | crates.io |
| [codespan-reporting](https://github.com/brendanzab/codespan) | 0.13.1 | Apache-2.0 | crates.io |
| [color](https://github.com/linebender/color) | 0.3.3 | Apache-2.0 OR MIT | crates.io |
| [colorchoice](https://github.com/rust-cli/anstyle.git) | 1.0.5 | MIT OR Apache-2.0 | crates.io |
| [combine](https://github.com/Marwes/combine) | 4.6.9 | MIT | crates.io |
| [compression-codecs](https://github.com/Nullus157/async-compression) | 0.4.51 | MIT OR Apache-2.0 | crates.io |
| [compression-core](https://github.com/Nullus157/async-compression) | 0.4.34 | MIT OR Apache-2.0 | crates.io |
| [const-oid](https://github.com/RustCrypto/formats) | 0.10.2 | Apache-2.0 OR MIT | crates.io |
| [const_panic](https://github.com/rodrimati1992/const_panic/) | 0.2.17 | Zlib | crates.io |
| [cpal](https://github.com/RustAudio/cpal) | 0.18.2 | Apache-2.0 | git |
| [cpufeatures](https://github.com/RustCrypto/utils) | 0.3.1 | MIT OR Apache-2.0 | crates.io |
| [crc32fast](https://github.com/srijs/rust-crc32fast) | 1.5.3 | MIT OR Apache-2.0 | crates.io |
| [crossbeam-utils](https://github.com/crossbeam-rs/crossbeam) | 0.8.23 | MIT OR Apache-2.0 | crates.io |
| [crypto-common](https://github.com/RustCrypto/traits) | 0.2.2 | MIT OR Apache-2.0 | crates.io |
| [cursor-icon](https://github.com/rust-windowing/cursor-icon) | 1.2.0 | MIT OR Apache-2.0 OR Zlib | crates.io |
| [darling](https://github.com/TedDriggs/darling) | 0.24.1 | MIT | crates.io |
| [darling_core](https://github.com/TedDriggs/darling) | 0.24.1 | MIT | crates.io |
| [darling_macro](https://github.com/TedDriggs/darling) | 0.24.1 | MIT | crates.io |
| [dashmap](https://github.com/xacrimon/dashmap) | 6.2.1 | MIT | crates.io |
| [dasp_sample](https://github.com/rustaudio/sample.git) | 0.11.0 | MIT OR Apache-2.0 | crates.io |
| [data-encoding](https://github.com/ia0/data-encoding) | 2.12.0 | MIT | crates.io |
| [deflate64](https://github.com/anatawa12/deflate64-rs) | 0.1.12 | MIT | crates.io |
| [defmt](https://github.com/knurling-rs/defmt) | 1.2.0 | MIT OR Apache-2.0 | crates.io |
| [defmt-macros](https://github.com/knurling-rs/defmt) | 1.2.0 | MIT OR Apache-2.0 | crates.io |
| [defmt-parser](https://github.com/knurling-rs/defmt) | 1.1.0 | MIT OR Apache-2.0 | crates.io |
| [deranged](https://github.com/jhpratt/deranged) | 0.5.9 | MIT OR Apache-2.0 | crates.io |
| [digest](https://github.com/RustCrypto/traits) | 0.11.3 | MIT OR Apache-2.0 | crates.io |
| [directories](https://github.com/soc/directories-rs) | 6.0.0 | MIT OR Apache-2.0 | crates.io |
| [dirs](https://codeberg.org/dirs/dirs-rs) | 7.0.0 | MIT OR Apache-2.0 | crates.io |
| [dirs-sys](https://github.com/dirs-dev/dirs-sys-rs) | 0.5.0 | MIT OR Apache-2.0 | crates.io |
| [displaydoc](https://github.com/yaahc/displaydoc) | 0.2.7 | MIT OR Apache-2.0 | crates.io |
| [dlib](https://github.com/elinorbgr/dlib) | 0.5.3 | MIT | crates.io |
| [document-features](https://github.com/slint-ui/document-features) | 0.2.12 | MIT OR Apache-2.0 | crates.io |
| [dontfrag](https://github.com/nicbn/dontfrag-rs) | 1.0.2 | MIT OR Apache-2.0 | crates.io |
| [dpi](https://github.com/rust-windowing/winit) | 0.1.2 | Apache-2.0 AND MIT | crates.io |
| [dunce](https://gitlab.com/kornelski/dunce) | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 | crates.io |
| [dyn-clone](https://github.com/dtolnay/dyn-clone) | 1.0.20 | MIT OR Apache-2.0 | crates.io |
| [easyfft](https://github.com/WalterSmuts/easyfft) | 0.4.2 | MIT OR Apache-2.0 | crates.io |
| [ecolor](https://github.com/emilk/egui) | 0.37.0 | MIT OR Apache-2.0 | crates.io |
| [egui](https://github.com/emilk/egui) | 0.37.0 | MIT OR Apache-2.0 | crates.io |
| [egui-wgpu](https://github.com/emilk/egui/tree/main/crates/egui-wgpu) | 0.37.0 | MIT OR Apache-2.0 | crates.io |
| [egui-winit](https://github.com/emilk/egui/tree/main/crates/egui-winit) | 0.37.0 | MIT OR Apache-2.0 | crates.io |
| [either](https://github.com/rayon-rs/either) | 1.19.0 | MIT OR Apache-2.0 | crates.io |
| [emath](https://github.com/emilk/egui/tree/main/crates/emath) | 0.37.0 | MIT OR Apache-2.0 | crates.io |
| [embed-resource](https://github.com/nabijaczleweli/rust-embed-resource) | 3.0.12 | MIT | crates.io |
| [encoding_rs](https://github.com/hsivonen/encoding_rs) | 0.8.42 | (Apache-2.0 OR MIT) AND BSD-3-Clause | crates.io |
| [env_filter](https://github.com/rust-cli/env_logger) | 2.0.0 | MIT OR Apache-2.0 | crates.io |
| [env_logger](https://github.com/rust-cli/env_logger) | 0.11.11 | MIT OR Apache-2.0 | crates.io |
| [epaint](https://github.com/emilk/egui/tree/main/crates/epaint) | 0.37.0 | MIT OR Apache-2.0 | crates.io |
| [epaint_default_fonts](https://github.com/emilk/egui/tree/main/crates/epaint_default_fonts) | 0.37.0 | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 | crates.io |
| [equivalent](https://github.com/indexmap-rs/equivalent) | 1.0.3 | Apache-2.0 OR MIT | crates.io |
| [erased-serde](https://github.com/dtolnay/erased-serde) | 0.4.11 | MIT OR Apache-2.0 | crates.io |
| [euclid](https://github.com/servo/euclid) | 0.22.14 | MIT OR Apache-2.0 | crates.io |
| [fastrand](https://github.com/smol-rs/fastrand) | 2.5.0 | Apache-2.0 OR MIT | crates.io |
| [fdeflate](https://github.com/image-rs/fdeflate) | 0.3.7 | MIT OR Apache-2.0 | crates.io |
| [fearless_simd](https://github.com/linebender/fearless_simd) | 0.4.1 | Apache-2.0 OR MIT | crates.io |
| [find-msvc-tools](https://github.com/rust-lang/cc-rs) | 0.1.15 | MIT OR Apache-2.0 | crates.io |
| [flate2](https://github.com/rust-lang/flate2-rs) | 1.1.10 | MIT OR Apache-2.0 | crates.io |
| [fnv](https://github.com/servo/rust-fnv) | 1.0.7 | Apache-2.0 / MIT | crates.io |
| [foldhash](https://github.com/orlp/foldhash) | 0.2.0 | Zlib | crates.io |
| [font-types](https://github.com/googlefonts/fontations) | 0.12.7 | MIT OR Apache-2.0 | crates.io |
| [form_urlencoded](https://github.com/servo/rust-url) | 1.2.2 | MIT OR Apache-2.0 | crates.io |
| [funty](https://github.com/myrrlyn/funty) | 2.0.0 | MIT | crates.io |
| [futures](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-channel](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-core](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-executor](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-io](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-macro](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-sink](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-task](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [futures-timer](https://github.com/async-rs/futures-timer) | 3.0.4 | MIT/Apache-2.0 | crates.io |
| [futures-util](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [generic-array](https://github.com/fizyk20/generic-array.git) | 0.12.4 | MIT | crates.io |
| [generic_singleton](https://github.com/WalterSmuts/generic_singleton) | 0.5.3 | MIT OR Apache-2.0 | crates.io |
| [getrandom](https://github.com/rust-random/getrandom) | 0.2.17 | MIT OR Apache-2.0 | crates.io |
| [getrandom](https://github.com/rust-random/getrandom) | 0.3.4 | MIT OR Apache-2.0 | crates.io |
| [getrandom](https://github.com/rust-random/getrandom) | 0.4.3 | MIT OR Apache-2.0 | crates.io |
| [gilrs](https://gitlab.com/gilrs-project/gilrs) | 0.11.2 | Apache-2.0/MIT | crates.io |
| [gilrs-core](https://gitlab.com/gilrs-project/gilrs) | 0.6.8 | Apache-2.0/MIT | crates.io |
| [glam](https://github.com/bitshifter/glam-rs) | 0.34.1 | MIT OR Apache-2.0 | crates.io |
| [glifo](https://github.com/linebender/vello) | 0.3.0 | Apache-2.0 OR MIT | crates.io |
| [glow](https://github.com/grovesNL/glow) | 0.17.0 | MIT OR Apache-2.0 OR Zlib | crates.io |
| [governor](https://github.com/boinkor-net/governor.git) | 0.10.4 | MIT | crates.io |
| [gpu-allocator](https://github.com/Traverse-Research/gpu-allocator) | 0.28.0 | MIT OR Apache-2.0 | git |
| [guillotiere](https://github.com/nical/guillotiere) | 0.7.0 | MIT/Apache-2.0 | crates.io |
| [half](https://github.com/VoidStarKat/half-rs) | 2.7.1 | MIT OR Apache-2.0 | crates.io |
| [harfrust](https://github.com/harfbuzz/harfrust) | 0.12.0 | MIT | crates.io |
| [hashbrown](https://github.com/rust-lang/hashbrown) | 0.12.3 | MIT OR Apache-2.0 | crates.io |
| [hashbrown](https://github.com/rust-lang/hashbrown) | 0.14.5 | MIT OR Apache-2.0 | crates.io |
| [hashbrown](https://github.com/rust-lang/hashbrown) | 0.16.1 | MIT OR Apache-2.0 | crates.io |
| [hashbrown](https://github.com/rust-lang/hashbrown) | 0.17.1 | MIT OR Apache-2.0 | crates.io |
| [heck](https://github.com/withoutboats/heck) | 0.5.0 | MIT OR Apache-2.0 | crates.io |
| [hex](https://github.com/KokaKiwi/rust-hex) | 0.4.3 | MIT OR Apache-2.0 | crates.io |
| [http](https://github.com/hyperium/http) | 1.5.0 | MIT OR Apache-2.0 | crates.io |
| [http-body](https://github.com/hyperium/http-body) | 1.1.0 | MIT | crates.io |
| [http-body-util](https://github.com/hyperium/http-body) | 0.1.5 | MIT | crates.io |
| [httparse](https://github.com/seanmonstar/httparse) | 1.10.1 | MIT OR Apache-2.0 | crates.io |
| [httpdate](https://github.com/pyfisch/httpdate) | 1.0.4 | MIT OR Apache-2.0 | crates.io |
| [hybrid-array](https://github.com/RustCrypto/hybrid-array) | 0.4.15 | MIT OR Apache-2.0 | crates.io |
| [hyper](https://github.com/hyperium/hyper) | 1.13.1 | MIT | crates.io |
| [hyper-rustls](https://github.com/rustls/hyper-rustls) | 0.27.11 | Apache-2.0 OR ISC OR MIT | crates.io |
| [hyper-util](https://github.com/hyperium/hyper-util) | 0.1.23 | MIT | crates.io |
| [iana-time-zone](https://github.com/strawlab/iana-time-zone) | 0.1.65 | MIT OR Apache-2.0 | crates.io |
| [icu_collections](https://github.com/unicode-org/icu4x) | 2.3.0 | Unicode-3.0 | crates.io |
| [icu_locale_core](https://github.com/unicode-org/icu4x) | 2.3.0 | Unicode-3.0 | crates.io |
| [icu_normalizer](https://github.com/unicode-org/icu4x) | 2.3.0 | Unicode-3.0 | crates.io |
| [icu_normalizer_data](https://github.com/unicode-org/icu4x) | 2.3.0 | Unicode-3.0 | crates.io |
| [icu_properties](https://github.com/unicode-org/icu4x) | 2.3.0 | Unicode-3.0 | crates.io |
| [icu_properties_data](https://github.com/unicode-org/icu4x) | 2.3.0 | Unicode-3.0 | crates.io |
| [icu_provider](https://github.com/unicode-org/icu4x) | 2.3.1 | Unicode-3.0 | crates.io |
| [ident_case](https://github.com/TedDriggs/ident_case) | 1.0.1 | MIT/Apache-2.0 | crates.io |
| [idna](https://github.com/servo/rust-url/) | 1.1.0 | MIT OR Apache-2.0 | crates.io |
| [idna_adapter](https://github.com/hsivonen/idna_adapter) | 1.2.2 | Apache-2.0 OR MIT | crates.io |
| [indexmap](https://github.com/bluss/indexmap) | 1.9.3 | Apache-2.0 OR MIT | crates.io |
| [indexmap](https://github.com/indexmap-rs/indexmap) | 2.14.2 | Apache-2.0 OR MIT | crates.io |
| [intervaltree](https://github.com/main--/rust-intervaltree) | 0.2.7 | MIT | crates.io |
| [ipnet](https://github.com/krisprice/ipnet) | 2.12.3 | MIT OR Apache-2.0 | crates.io |
| [is_terminal_polyfill](https://github.com/polyfill-rs/is_terminal_polyfill) | 1.70.2 | MIT OR Apache-2.0 | crates.io |
| [itertools](https://github.com/rust-itertools/itertools) | 0.15.0 | MIT OR Apache-2.0 | crates.io |
| [itoa](https://github.com/dtolnay/itoa) | 1.0.18 | MIT OR Apache-2.0 | crates.io |
| [jiff](https://github.com/BurntSushi/jiff) | 0.2.38 | Unlicense OR MIT | crates.io |
| [jiff](https://github.com/BurntSushi/jiff) | 1.1.1 | Unlicense OR MIT | crates.io |
| [jiff-core](https://github.com/BurntSushi/jiff) | 0.1.1 | Unlicense OR MIT | crates.io |
| [jiff-core](https://github.com/BurntSushi/jiff) | 1.1.1 | Unlicense OR MIT | crates.io |
| [jiff-static](https://github.com/BurntSushi/jiff) | 0.2.38 | Unlicense OR MIT | crates.io |
| [jni](https://github.com/jni-rs/jni-rs) | 0.21.1 | MIT/Apache-2.0 | crates.io |
| [jni](https://github.com/jni-rs/jni-rs) | 0.22.4 | MIT OR Apache-2.0 | crates.io |
| [jni-macros](https://github.com/jni-rs/jni-rs) | 0.22.4 | MIT OR Apache-2.0 | crates.io |
| [jni-sys](https://github.com/jni-rs/jni-sys) | 0.3.1 | MIT OR Apache-2.0 | crates.io |
| [jni-sys](https://github.com/jni-rs/jni-sys) | 0.4.1 | MIT OR Apache-2.0 | crates.io |
| [jni-sys-macros](https://github.com/jni-rs/jni-sys) | 0.4.1 | MIT OR Apache-2.0 | crates.io |
| [jobserver](https://github.com/rust-lang/jobserver-rs) | 0.1.35 | MIT OR Apache-2.0 | crates.io |
| [khronos-egl](https://github.com/timothee-haudebourg/khronos-egl) | 6.0.0 | MIT/Apache-2.0 | crates.io |
| [kurbo](https://github.com/linebender/kurbo) | 0.13.1 | Apache-2.0 OR MIT | crates.io |
| [lazy_static](https://github.com/rust-lang-nursery/lazy-static.rs) | 1.5.1 | MIT OR Apache-2.0 | crates.io |
| [leaky-bucket](https://github.com/udoprog/leaky-bucket) | 1.1.5 | MIT OR Apache-2.0 | crates.io |
| [libc](https://github.com/rust-lang/libc) | 0.2.191 | MIT OR Apache-2.0 | crates.io |
| [libloading](https://github.com/nagisa/rust_libloading/) | 0.8.9 | ISC | crates.io |
| [libm](https://github.com/rust-lang/compiler-builtins) | 0.2.16 | MIT | crates.io |
| [librqbit](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-bencode](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| librqbit-buffers | 9.1.0 | Apache-2.0 | crates.io |
| librqbit-clone-to-owned | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-core](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-dht](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-dualstack-sockets](https://github.com/ikatson/librqbit-dualstack-sockets) | 0.7.0 | Apache-2.0 | crates.io |
| [librqbit-lsd](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-peer-protocol](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-sha1-wrapper](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-tracker-comms](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-upnp](https://github.com/ikatson/rqbit) | 9.1.0 | Apache-2.0 | crates.io |
| [librqbit-utp](https://github.com/ikatson/librqbit-utp) | 0.7.0 | Apache-2.0 | crates.io |
| [linebender_resource_handle](https://github.com/linebender/raw_resource_handle) | 0.1.1 | Apache-2.0 OR MIT | crates.io |
| [litemap](https://github.com/unicode-org/icu4x) | 0.8.3 | Unicode-3.0 | crates.io |
| [litrs](https://github.com/LukasKalbertodt/litrs) | 1.0.1 | MIT OR Apache-2.0 | crates.io |
| [lock_api](https://github.com/Amanieu/parking_lot) | 0.4.14 | MIT OR Apache-2.0 | crates.io |
| [lock_api](https://github.com/Amanieu/parking_lot) | 0.5.0 | MIT OR Apache-2.0 | crates.io |
| [log](https://github.com/rust-lang/log) | 0.4.34 | MIT OR Apache-2.0 | crates.io |
| [lru-slab](https://github.com/Ralith/lru-slab) | 0.1.3 | MIT OR Apache-2.0 OR Zlib | crates.io |
| [lua-src](https://github.com/mlua-rs/lua-src-rs) | 551.0.2 | MIT | crates.io |
| [luajit-src](https://github.com/mlua-rs/luajit-src-rs) | 210.7.4+c6ffc14 | MIT | crates.io |
| [lzma-rust2](https://github.com/hasenbanck/lzma-rust2/) | 0.23.0 | Apache-2.0 | crates.io |
| [matchit](https://github.com/ibraheemdev/matchit) | 0.8.4 | MIT AND BSD-3-Clause | crates.io |
| [md-5](https://github.com/RustCrypto/hashes) | 0.11.0 | MIT OR Apache-2.0 | crates.io |
| [memchr](https://github.com/BurntSushi/memchr) | 2.8.3 | Unlicense OR MIT | crates.io |
| [memmap2](https://github.com/RazrFalcon/memmap2-rs) | 0.9.11 | MIT OR Apache-2.0 | crates.io |
| [metrics](https://github.com/metrics-rs/metrics) | 0.24.6 | MIT | crates.io |
| [mime](https://github.com/hyperium/mime) | 0.3.18 | MIT OR Apache-2.0 | crates.io |
| [mime_guess](https://github.com/abonander/mime_guess) | 2.0.5 | MIT | crates.io |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 0.8.9 | MIT OR Zlib OR Apache-2.0 | crates.io |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 0.9.1 | MIT OR Zlib OR Apache-2.0 | crates.io |
| [mio](https://github.com/tokio-rs/mio) | 1.2.4 | MIT | crates.io |
| [mlua](https://github.com/mlua-rs/mlua) | 0.12.2 | MIT | crates.io |
| [mlua-sys](https://github.com/mlua-rs/mlua) | 0.13.0 | MIT | crates.io |
| [msi](https://github.com/mdsteele/rust-msi) | 0.10.0 | MIT | crates.io |
| [multiversion_no_op](https://github.com/hsivonen/multiversion_no_op) | 1.0.0 | Apache-2.0 OR MIT | crates.io |
| [naga](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [naga-types](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [ndk](https://github.com/rust-mobile/ndk) | 0.9.0 | MIT OR Apache-2.0 | crates.io |
| [ndk-context](https://github.com/rust-windowing/android-ndk-rs) | 0.1.1 | MIT OR Apache-2.0 | crates.io |
| [ndk-sys](https://github.com/rust-mobile/ndk) | 0.6.0+11769913 | MIT OR Apache-2.0 | crates.io |
| [network-interface](https://github.com/EstebanBorai/network-interface) | 2.0.5 | MIT OR Apache-2.0 | crates.io |
| [nix](https://github.com/nix-rust/nix) | 0.30.1 | MIT | crates.io |
| [nnnoiseless](https://github.com/jneem/nnnoiseless) | 0.5.2 | BSD-3-Clause | crates.io |
| [nohash-hasher](https://github.com/paritytech/nohash-hasher) | 0.2.0 | Apache-2.0 OR MIT | crates.io |
| [nonzero_ext](https://github.com/antifuchs/nonzero_ext) | 0.3.0 | Apache-2.0 | crates.io |
| [num](https://github.com/rust-num/num) | 0.2.1 | MIT/Apache-2.0 | crates.io |
| [num-complex](https://github.com/rust-num/num-complex) | 0.2.4 | MIT/Apache-2.0 | crates.io |
| [num-complex](https://github.com/rust-num/num-complex) | 0.4.6 | MIT OR Apache-2.0 | crates.io |
| [num-conv](https://github.com/jhpratt/num-conv) | 0.2.2 | MIT OR Apache-2.0 | crates.io |
| [num-derive](https://github.com/rust-num/num-derive) | 0.4.2 | MIT OR Apache-2.0 | crates.io |
| [num-integer](https://github.com/rust-num/num-integer) | 0.1.47 | MIT OR Apache-2.0 | crates.io |
| [num-iter](https://github.com/rust-num/num-iter) | 0.1.46 | MIT OR Apache-2.0 | crates.io |
| [num-rational](https://github.com/rust-num/num-rational) | 0.2.4 | MIT/Apache-2.0 | crates.io |
| [num-traits](https://github.com/rust-num/num-traits) | 0.2.19 | MIT OR Apache-2.0 | crates.io |
| [num_enum](https://github.com/illicitonion/num_enum) | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | crates.io |
| [num_enum_derive](https://github.com/illicitonion/num_enum) | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | crates.io |
| [once_cell](https://github.com/matklad/once_cell) | 1.21.4 | MIT OR Apache-2.0 | crates.io |
| [option-ext](https://github.com/soc/option-ext.git) | 0.2.0 | MPL-2.0 | crates.io |
| [ordered-float](https://github.com/reem/rust-ordered-float) | 2.10.1 | MIT | crates.io |
| [ordered-float](https://github.com/reem/rust-ordered-float) | 5.5.0 | MIT | crates.io |
| [owned_ttf_parser](https://github.com/alexheretic/owned-ttf-parser) | 0.25.1 | Apache-2.0 | crates.io |
| [parking_lot](https://github.com/Amanieu/parking_lot) | 0.12.5 | MIT OR Apache-2.0 | crates.io |
| [parking_lot](https://github.com/Amanieu/parking_lot) | 0.13.0 | MIT OR Apache-2.0 | crates.io |
| [parking_lot_core](https://github.com/Amanieu/parking_lot) | 0.10.0 | MIT OR Apache-2.0 | crates.io |
| [parking_lot_core](https://github.com/Amanieu/parking_lot) | 0.9.12 | MIT OR Apache-2.0 | crates.io |
| [peniko](https://github.com/linebender/peniko) | 0.6.1 | Apache-2.0 OR MIT | crates.io |
| [percent-encoding](https://github.com/servo/rust-url/) | 2.3.2 | MIT OR Apache-2.0 | crates.io |
| [pin-project-lite](https://github.com/taiki-e/pin-project-lite) | 0.2.17 | Apache-2.0 OR MIT | crates.io |
| [pkg-config](https://github.com/rust-lang/pkg-config-rs) | 0.3.34 | MIT OR Apache-2.0 | crates.io |
| [png](https://github.com/image-rs/image-png) | 0.18.1 | MIT OR Apache-2.0 | crates.io |
| [pollster](https://github.com/zesterer/pollster) | 1.0.1 | Apache-2.0/MIT | crates.io |
| [polycool](https://github.com/linebender/kurbo) | 0.4.0 | MIT OR Apache-2.0 | crates.io |
| [portable-atomic](https://github.com/taiki-e/portable-atomic) | 1.15.0 | Apache-2.0 OR MIT | crates.io |
| [portable-atomic-util](https://github.com/taiki-e/portable-atomic-util) | 0.2.8 | Apache-2.0 OR MIT | crates.io |
| [potential_utf](https://github.com/unicode-org/icu4x) | 0.1.6 | Unicode-3.0 | crates.io |
| [powerfmt](https://github.com/jhpratt/powerfmt) | 0.2.1 | MIT OR Apache-2.0 | crates.io |
| [ppv-lite86](https://github.com/cryptocorrosion/cryptocorrosion) | 0.2.21 | MIT OR Apache-2.0 | crates.io |
| [presser](https://github.com/EmbarkStudios/presser) | 0.3.1 | MIT OR Apache-2.0 | crates.io |
| [primal-check](https://github.com/huonw/primal) | 0.3.4 | MIT OR Apache-2.0 | crates.io |
| [proc-macro-crate](https://github.com/bkchr/proc-macro-crate) | 3.5.0 | MIT OR Apache-2.0 | crates.io |
| [proc-macro2](https://github.com/dtolnay/proc-macro2) | 1.0.107 | MIT OR Apache-2.0 | crates.io |
| [profiling](https://github.com/aclysma/profiling) | 1.0.18 | MIT OR Apache-2.0 | crates.io |
| [pulldown-cmark](https://github.com/raphlinus/pulldown-cmark) | 0.13.6 | MIT | crates.io |
| [qrcode](https://github.com/kennytm/qrcode-rust) | 0.14.1 | MIT OR Apache-2.0 | crates.io |
| [quanta](https://github.com/metrics-rs/quanta) | 0.12.6 | MIT | crates.io |
| [quick-xml](https://github.com/tafia/quick-xml) | 0.41.0 | MIT | crates.io |
| [quinn](https://github.com/quinn-rs/quinn) | 0.11.12 | MIT OR Apache-2.0 | crates.io |
| [quinn-proto](https://github.com/quinn-rs/quinn) | 0.11.19 | MIT OR Apache-2.0 | crates.io |
| [quinn-udp](https://github.com/quinn-rs/quinn) | 0.5.16 | MIT OR Apache-2.0 | crates.io |
| [quote](https://github.com/dtolnay/quote) | 1.0.47 | MIT OR Apache-2.0 | crates.io |
| [radium](https://github.com/bitvecto-rs/radium) | 0.7.0 | MIT | crates.io |
| [rand](https://github.com/rust-random/rand) | 0.10.5 | MIT OR Apache-2.0 | crates.io |
| [rand](https://github.com/rust-random/rand) | 0.9.5 | MIT OR Apache-2.0 | crates.io |
| [rand_chacha](https://github.com/rust-random/rand) | 0.9.0 | MIT OR Apache-2.0 | crates.io |
| [rand_core](https://github.com/rust-random/rand_core) | 0.10.1 | MIT OR Apache-2.0 | crates.io |
| [rand_core](https://github.com/rust-random/rand) | 0.9.5 | MIT OR Apache-2.0 | crates.io |
| [rand_pcg](https://github.com/rust-random/rngs) | 0.10.3 | MIT OR Apache-2.0 | crates.io |
| [rapidhash](https://github.com/hoxxep/rapidhash) | 4.5.1 | MIT OR Apache-2.0 | crates.io |
| [raw-window-handle](https://github.com/rust-windowing/raw-window-handle) | 0.6.2 | MIT OR Apache-2.0 OR Zlib | crates.io |
| [read-fonts](https://github.com/googlefonts/fontations) | 0.41.0 | MIT OR Apache-2.0 | crates.io |
| [realfft](https://github.com/HEnquist/realfft) | 3.5.1 | MIT | crates.io |
| [ref-cast](https://github.com/dtolnay/ref-cast) | 1.0.27 | MIT OR Apache-2.0 | crates.io |
| [ref-cast-impl](https://github.com/dtolnay/ref-cast) | 1.0.27 | MIT OR Apache-2.0 | crates.io |
| [regex](https://github.com/rust-lang/regex) | 1.13.1 | MIT OR Apache-2.0 | crates.io |
| [regex-automata](https://github.com/rust-lang/regex) | 0.4.18 | MIT OR Apache-2.0 | crates.io |
| [regex-syntax](https://github.com/rust-lang/regex) | 0.8.11 | MIT OR Apache-2.0 | crates.io |
| [renderdoc-sys](https://github.com/ebkalderon/renderdoc-rs) | 1.1.0 | MIT OR Apache-2.0 | crates.io |
| [reqwest](https://github.com/seanmonstar/reqwest) | 0.13.6 | MIT OR Apache-2.0 | crates.io |
| [ring](https://github.com/briansmith/ring) | 0.17.14 | Apache-2.0 AND ISC | crates.io |
| [ringbuf](https://github.com/agerasev/ringbuf.git) | 0.4.8 | MIT/Apache-2.0 | crates.io |
| [rlimit](https://github.com/Nugine/rlimit/) | 0.11.0 | MIT | crates.io |
| [rustc-hash](https://github.com/rust-lang-nursery/rustc-hash) | 1.1.0 | Apache-2.0/MIT | crates.io |
| [rustc-hash](https://github.com/rust-lang/rustc-hash) | 2.1.3 | Apache-2.0 OR MIT | crates.io |
| [rustc_version](https://github.com/djc/rustc-version-rs) | 0.4.1 | MIT OR Apache-2.0 | crates.io |
| [rustfft](https://github.com/ejmahler/RustFFT) | 6.4.1 | MIT OR Apache-2.0 | crates.io |
| [rustls](https://github.com/rustls/rustls) | 0.23.46 | Apache-2.0 OR ISC OR MIT | crates.io |
| [rustls-pki-types](https://github.com/rustls/pki-types) | 1.15.1 | MIT OR Apache-2.0 | crates.io |
| [rustls-platform-verifier](https://github.com/rustls/rustls-platform-verifier) | 0.7.1 | MIT OR Apache-2.0 | crates.io |
| [rustls-platform-verifier-android](https://github.com/rustls/rustls-platform-verifier) | 0.2.0 | MIT OR Apache-2.0 | crates.io |
| [rustls-webpki](https://github.com/rustls/webpki) | 0.103.16 | ISC | crates.io |
| [rustversion](https://github.com/dtolnay/rustversion) | 1.0.23 | MIT OR Apache-2.0 | crates.io |
| [ryu](https://github.com/dtolnay/ryu) | 1.0.23 | Apache-2.0 OR BSL-1.0 | crates.io |
| [same-file](https://github.com/BurntSushi/same-file) | 1.0.6 | Unlicense/MIT | crates.io |
| [schemars](https://github.com/GREsau/schemars) | 0.9.0 | MIT | crates.io |
| [schemars](https://github.com/GREsau/schemars) | 1.2.3 | MIT | crates.io |
| [scopeguard](https://github.com/bluss/scopeguard) | 1.2.0 | MIT OR Apache-2.0 | crates.io |
| [self_cell](https://github.com/Voultapher/self_cell) | 1.3.0 | Apache-2.0 OR GPL-2.0-only | crates.io |
| [semver](https://github.com/dtolnay/semver) | 1.0.28 | MIT OR Apache-2.0 | crates.io |
| [serde](https://github.com/serde-rs/serde) | 1.0.229 | MIT OR Apache-2.0 | crates.io |
| [serde-value](https://github.com/arcnmx/serde-value) | 0.7.0 | MIT | crates.io |
| [serde_core](https://github.com/serde-rs/serde) | 1.0.229 | MIT OR Apache-2.0 | crates.io |
| [serde_derive](https://github.com/serde-rs/serde) | 1.0.229 | MIT OR Apache-2.0 | crates.io |
| [serde_html_form](https://github.com/jplatte/serde_html_form) | 0.2.8 | MIT | crates.io |
| [serde_json](https://github.com/serde-rs/json) | 1.0.154 | MIT OR Apache-2.0 | crates.io |
| [serde_path_to_error](https://github.com/dtolnay/path-to-error) | 0.1.20 | MIT OR Apache-2.0 | crates.io |
| [serde_spanned](https://github.com/toml-rs/toml) | 1.1.1 | MIT OR Apache-2.0 | crates.io |
| [serde_urlencoded](https://github.com/nox/serde_urlencoded) | 0.7.1 | MIT/Apache-2.0 | crates.io |
| [serde_with](https://github.com/jonasbb/serde_with/) | 3.25.0 | MIT OR Apache-2.0 | crates.io |
| [serde_with_macros](https://github.com/jonasbb/serde_with/) | 3.25.0 | MIT OR Apache-2.0 | crates.io |
| [sevenz-rust2](https://github.com/hasenbanck/sevenz-rust) | 0.24.1 | Apache-2.0 | crates.io |
| [sha2](https://github.com/RustCrypto/hashes) | 0.11.0 | MIT OR Apache-2.0 | crates.io |
| [shlex](https://github.com/comex/rust-shlex) | 2.0.1 | MIT OR Apache-2.0 | crates.io |
| [simd-adler32](https://github.com/mcountryman/simd-adler32) | 0.3.10 | MIT | crates.io |
| [simd_cesu8](https://github.com/seancroach/simd_cesu8) | 1.2.0 | Apache-2.0 OR MIT | crates.io |
| [simdutf8](https://github.com/rusticstuff/simdutf8) | 0.1.5 | MIT OR Apache-2.0 | crates.io |
| [size_format](https://github.com/aticu/size_format) | 1.0.2 | MIT OR Apache-2.0 | crates.io |
| [skrifa](https://github.com/googlefonts/fontations) | 0.44.0 | MIT OR Apache-2.0 | crates.io |
| [slab](https://github.com/tokio-rs/slab) | 0.4.12 | MIT | crates.io |
| [smallvec](https://github.com/servo/rust-smallvec) | 1.16.3 | MIT OR Apache-2.0 | crates.io |
| [smol_str](https://github.com/rust-analyzer/smol_str) | 0.2.2 | MIT OR Apache-2.0 | crates.io |
| [socket2](https://github.com/rust-lang/socket2) | 0.6.5 | MIT OR Apache-2.0 | crates.io |
| [spinning_top](https://github.com/rust-osdev/spinning_top) | 0.3.1 | MIT OR Apache-2.0 | crates.io |
| [spirv](https://github.com/gfx-rs/rspirv) | 0.4.0+sdk-1.4.341.0 | Apache-2.0 | crates.io |
| [stable_deref_trait](https://github.com/storyyeller/stable_deref_trait) | 1.2.1 | MIT OR Apache-2.0 | crates.io |
| [static_assertions](https://github.com/nvzqz/static-assertions-rs) | 1.1.0 | MIT OR Apache-2.0 | crates.io |
| [strength_reduce](http://github.com/ejmahler/strength_reduce) | 0.2.4 | MIT OR Apache-2.0 | crates.io |
| [strsim](https://github.com/rapidfuzz/strsim-rs) | 0.11.1 | MIT | crates.io |
| [subtle](https://github.com/dalek-cryptography/subtle) | 2.6.1 | BSD-3-Clause | crates.io |
| [syn](https://github.com/dtolnay/syn) | 2.0.119 | MIT OR Apache-2.0 | crates.io |
| [syn](https://github.com/dtolnay/syn) | 3.0.9 | MIT OR Apache-2.0 | crates.io |
| [sync_wrapper](https://github.com/Actyx/sync_wrapper) | 1.0.3 | Apache-2.0 | crates.io |
| [synstructure](https://github.com/mystor/synstructure) | 0.14.0 | MIT | crates.io |
| [tap](https://github.com/myrrlyn/tap) | 1.0.1 | MIT | crates.io |
| [termcolor](https://github.com/BurntSushi/termcolor) | 1.4.1 | Unlicense OR MIT | crates.io |
| [texpresso](https://github.com/jansol/texpresso) | 2.0.2 | MIT | crates.io |
| [thiserror](https://github.com/dtolnay/thiserror) | 1.0.69 | MIT OR Apache-2.0 | crates.io |
| [thiserror](https://github.com/dtolnay/thiserror) | 2.0.21 | MIT OR Apache-2.0 | crates.io |
| [thiserror-impl](https://github.com/dtolnay/thiserror) | 1.0.69 | MIT OR Apache-2.0 | crates.io |
| [thiserror-impl](https://github.com/dtolnay/thiserror) | 2.0.21 | MIT OR Apache-2.0 | crates.io |
| [time](https://github.com/time-rs/time) | 0.3.55 | MIT OR Apache-2.0 | crates.io |
| [time-core](https://github.com/time-rs/time) | 0.1.9 | MIT OR Apache-2.0 | crates.io |
| [time-macros](https://github.com/time-rs/time) | 0.2.32 | MIT OR Apache-2.0 | crates.io |
| [tinystr](https://github.com/unicode-org/icu4x) | 0.8.4 | Unicode-3.0 | crates.io |
| [tinyvec](https://github.com/Lokathor/tinyvec) | 1.13.3 | Zlib OR Apache-2.0 OR MIT | crates.io |
| [tokio](https://github.com/tokio-rs/tokio) | 1.54.0 | MIT | crates.io |
| [tokio-macros](https://github.com/tokio-rs/tokio) | 2.7.2 | MIT | crates.io |
| [tokio-rustls](https://github.com/rustls/tokio-rustls) | 0.26.6 | MIT OR Apache-2.0 | crates.io |
| [tokio-socks](https://github.com/sticnarf/tokio-socks) | 0.5.3 | MIT | crates.io |
| [tokio-stream](https://github.com/tokio-rs/tokio) | 0.1.19 | MIT | crates.io |
| [tokio-util](https://github.com/tokio-rs/tokio) | 0.7.20 | MIT | crates.io |
| [toml](https://github.com/toml-rs/toml) | 0.9.12+spec-1.1.0 | MIT OR Apache-2.0 | crates.io |
| [toml](https://github.com/toml-rs/toml) | 1.1.6+spec-1.1.0 | MIT OR Apache-2.0 | crates.io |
| [toml_datetime](https://github.com/toml-rs/toml) | 0.7.5+spec-1.1.0 | MIT OR Apache-2.0 | crates.io |
| [toml_datetime](https://github.com/toml-rs/toml) | 1.1.2+spec-1.1.0 | MIT OR Apache-2.0 | crates.io |
| [toml_edit](https://github.com/toml-rs/toml) | 0.25.17+spec-1.1.0 | MIT OR Apache-2.0 | crates.io |
| [toml_parser](https://github.com/toml-rs/toml) | 1.1.5+spec-1.1.0 | MIT OR Apache-2.0 | crates.io |
| [toml_writer](https://github.com/toml-rs/toml) | 1.1.2+spec-1.1.0 | MIT OR Apache-2.0 | crates.io |
| [tower](https://github.com/tower-rs/tower) | 0.5.3 | MIT | crates.io |
| [tower-http](https://github.com/tower-rs/tower-http) | 0.7.1 | MIT | crates.io |
| [tower-layer](https://github.com/tower-rs/tower) | 0.3.3 | MIT | crates.io |
| [tower-service](https://github.com/tower-rs/tower) | 0.3.3 | MIT | crates.io |
| [tracing](https://github.com/tokio-rs/tracing) | 0.1.44 | MIT | crates.io |
| [tracing-attributes](https://github.com/tokio-rs/tracing) | 0.1.31 | MIT | crates.io |
| [tracing-core](https://github.com/tokio-rs/tracing) | 0.1.36 | MIT | crates.io |
| [transpose](https://github.com/ejmahler/transpose) | 0.2.3 | MIT OR Apache-2.0 | crates.io |
| [try-lock](https://github.com/seanmonstar/try-lock) | 0.2.5 | MIT | crates.io |
| [ttf-parser](https://github.com/harfbuzz/ttf-parser) | 0.25.1 | MIT OR Apache-2.0 | crates.io |
| [type-map](https://github.com/kardeiz/type-map) | 0.5.1 | MIT/Apache-2.0 | crates.io |
| [typed-path](https://github.com/chipsenkbeil/typed-path) | 0.13.0 | MIT OR Apache-2.0 | crates.io |
| [typeid](https://github.com/dtolnay/typeid) | 1.0.3 | MIT OR Apache-2.0 | crates.io |
| [typenum](https://github.com/paholg/typenum) | 1.20.1 | MIT OR Apache-2.0 | crates.io |
| [typewit](https://github.com/rodrimati1992/typewit/) | 1.15.2 | Zlib | crates.io |
| [unicase](https://github.com/seanmonstar/unicase) | 2.10.0 | MIT OR Apache-2.0 | crates.io |
| [unicode-general-category](https://github.com/yeslogic/unicode-general-category) | 1.1.0 | Apache-2.0 | crates.io |
| [unicode-ident](https://github.com/dtolnay/unicode-ident) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | crates.io |
| [unicode-properties](https://github.com/unicode-rs/unicode-properties) | 0.1.4 | MIT/Apache-2.0 | crates.io |
| [unicode-segmentation](https://github.com/unicode-rs/unicode-segmentation) | 1.13.3 | MIT OR Apache-2.0 | crates.io |
| [unicode-width](https://github.com/unicode-rs/unicode-width) | 0.2.2 | MIT OR Apache-2.0 | crates.io |
| [unrar](https://github.com/muja/unrar.rs) | 0.5.8 | MIT OR Apache-2.0 | crates.io |
| [unrar_sys](https://github.com/muja/unrar.rs) | 0.5.8 | MIT OR Apache-2.0 | path |
| [untrusted](https://github.com/briansmith/untrusted) | 0.7.1 | ISC | crates.io |
| [untrusted](https://github.com/briansmith/untrusted) | 0.9.0 | ISC | crates.io |
| [ureq](https://github.com/algesten/ureq) | 3.5.0 | MIT OR Apache-2.0 | crates.io |
| [ureq-proto](https://github.com/algesten/ureq-proto) | 0.6.5 | MIT OR Apache-2.0 | crates.io |
| [url](https://github.com/servo/rust-url) | 2.5.8 | MIT OR Apache-2.0 | crates.io |
| [urlencoding](https://github.com/kornelski/rust_urlencoding) | 2.1.3 | MIT | crates.io |
| [utf8-zero](https://github.com/algesten/utf8-zero) | 0.8.1 | MIT OR Apache-2.0 | crates.io |
| [utf8_iter](https://github.com/hsivonen/utf8_iter) | 1.0.4 | Apache-2.0 OR MIT | crates.io |
| [utf8parse](https://github.com/alacritty/vte) | 0.2.2 | Apache-2.0 OR MIT | crates.io |
| [uuid](https://github.com/uuid-rs/uuid) | 1.28.0 | Apache-2.0 OR MIT | crates.io |
| vana-navigation | 0.1.0 | MIT | path |
| vana-touch-pad | 0.1.0 | MIT | path |
| [vec_map](https://github.com/contain-rs/vec-map) | 0.8.2 | MIT/Apache-2.0 | crates.io |
| [vello_common](https://github.com/linebender/vello) | 0.2.0 | Apache-2.0 OR MIT | crates.io |
| [vello_cpu](https://github.com/linebender/vello) | 0.2.0 | Apache-2.0 OR MIT | crates.io |
| [version_check](https://github.com/SergioBenitez/version_check) | 0.9.5 | MIT/Apache-2.0 | crates.io |
| [walkdir](https://github.com/BurntSushi/walkdir) | 2.5.0 | Unlicense/MIT | crates.io |
| [want](https://github.com/seanmonstar/want) | 0.3.2 | MIT | crates.io |
| [wayland-sys](https://github.com/smithay/wayland-rs) | 0.31.11 | MIT | crates.io |
| [web-time](https://github.com/daxpedda/web-time) | 1.1.0 | MIT OR Apache-2.0 | crates.io |
| [webbrowser](https://github.com/amodm/webbrowser-rs) | 1.2.4 | MIT OR Apache-2.0 | crates.io |
| [webpki-roots](https://github.com/rustls/webpki-roots) | 1.0.10 | CDLA-Permissive-2.0 | crates.io |
| [wgpu](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [wgpu-core](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [wgpu-core-deps-windows-linux-android](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [wgpu-hal](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [wgpu-naga-bridge](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [wgpu-types](https://github.com/gfx-rs/wgpu) | 30.0.1 | MIT OR Apache-2.0 | crates.io |
| [which](https://github.com/harryfei/which-rs.git) | 8.0.6 | MIT | crates.io |
| [widestring](https://github.com/VoidStarKat/widestring-rs) | 1.2.1 | MIT OR Apache-2.0 | crates.io |
| [winit](https://github.com/rust-windowing/winit) | 0.30.13 | Apache-2.0 | path |
| [winnow](https://github.com/winnow-rs/winnow) | 0.7.15 | MIT | crates.io |
| [winnow](https://github.com/winnow-rs/winnow) | 1.0.4 | MIT | crates.io |
| [writeable](https://github.com/unicode-org/icu4x) | 0.6.4 | Unicode-3.0 | crates.io |
| [wyz](https://github.com/myrrlyn/wyz) | 0.5.1 | MIT | crates.io |
| [yoke](https://github.com/unicode-org/icu4x) | 0.8.3 | Unicode-3.0 | crates.io |
| [yoke-derive](https://github.com/unicode-org/icu4x) | 0.8.4 | Unicode-3.0 | crates.io |
| [zerocopy](https://github.com/google/zerocopy) | 0.8.63 | BSD-2-Clause OR Apache-2.0 OR MIT | crates.io |
| [zerocopy-derive](https://github.com/google/zerocopy) | 0.8.63 | BSD-2-Clause OR Apache-2.0 OR MIT | crates.io |
| [zerofrom](https://github.com/unicode-org/icu4x) | 0.1.8 | Unicode-3.0 | crates.io |
| [zerofrom-derive](https://github.com/unicode-org/icu4x) | 0.1.8 | Unicode-3.0 | crates.io |
| [zeroize](https://github.com/RustCrypto/utils) | 1.9.1 | Apache-2.0 OR MIT | crates.io |
| [zerotrie](https://github.com/unicode-org/icu4x) | 0.2.5 | Unicode-3.0 | crates.io |
| [zerovec](https://github.com/unicode-org/icu4x) | 0.11.8 | Unicode-3.0 | crates.io |
| [zerovec-derive](https://github.com/unicode-org/icu4x) | 0.11.6 | Unicode-3.0 | crates.io |
| [zip](https://github.com/zip-rs/zip2) | 9.1.1 | MIT | crates.io |
| [zlib-rs](https://github.com/trifectatechfoundation/zlib-rs) | 0.6.8 | Zlib | crates.io |
| [zmij](https://github.com/dtolnay/zmij) | 1.0.23 | MIT | crates.io |
