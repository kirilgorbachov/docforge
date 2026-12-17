# Third-party license inventory

Generated from `cargo metadata --format-version 1 --locked` on 2026-12-17 for docforge 0.1.0. It includes all resolved packages across the host and configured release targets, not only code compiled on macOS.

The docforge source itself is dual-licensed `MIT OR Apache-2.0` (see `LICENSE-MIT` and `LICENSE-APACHE`). Third-party crates retain their own licenses and copyrights; they are used unmodified as dependencies. The full text of each license is available in the crate source and its upstream repository; the package tarballs / vendored source used for a release should be accompanied by those notices.

## Summary

| SPDX expression / license | Packages |
|---|---:|
| `MIT OR Apache-2.0` | 133 |
| `MIT` | 61 |
| `MIT/Apache-2.0` | 19 |
| `Apache-2.0 OR MIT` | 18 |
| `Unicode-3.0` | 18 |
| `Zlib` | 6 |
| `MPL-2.0` | 4 |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | 3 |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 3 |
| `Unlicense OR MIT` | 3 |
| `Zlib OR Apache-2.0 OR MIT` | 3 |
| `Apache-2.0` | 2 |
| `BlueOak-1.0.0` | 2 |
| `ISC` | 2 |
| `Unlicense/MIT` | 2 |
| `(Apache-2.0 OR MIT) AND BSD-3-Clause` | 1 |
| `0BSD OR MIT OR Apache-2.0` | 1 |
| `Apache-2.0 / MIT` | 1 |
| `Apache-2.0 OR BSL-1.0` | 1 |
| `BSD-3-Clause` | 1 |
| `CC0-1.0` | 1 |
| `CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception` | 1 |
| `CC0-1.0 OR MIT-0 OR Apache-2.0` | 1 |
| `MIT AND BSD-3-Clause` | 1 |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 1 |
| `MIT OR Zlib OR Apache-2.0` | 1 |

No dependency is GPL/AGPL. The following resolved packages use MPL-2.0 (file-level weak copyleft): `cssparser 0.36.0`, `cssparser-macros 0.6.1`, `dtoa-short 0.3.5`, `selectors 0.37.0`. They are used unmodified; their source is available upstream at the repository links below. Other non-MIT/Apache licenses are permissive (Unicode-3.0, Zlib, BSD, ISC, CC0, 0BSD, BlueOak-1.0.0, Unlicense, BSL-1.0) or dual-licensed with a permissive option. `r-efi` offers an LGPL option but is consumed under its MIT/Apache option. No docforge code is copied from these projects.

Any license texts or notices required by a dependency must accompany binary redistribution; release packaging should rebuild this inventory from the exact lockfile and include dependency license files. This file is an engineering record, not legal advice.

## Packages

| Crate | Version | License | Repository |
|---|---|---|---|
| `adler2` | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | https://github.com/oyvindln/adler2 |
| `aho-corasick` | 1.1.5 | Unlicense OR MIT | https://github.com/BurntSushi/aho-corasick |
| `allocator-api2` | 0.2.22 | MIT OR Apache-2.0 | https://github.com/zakarumych/allocator-api2 |
| `anstream` | 1.0.1 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| `anstyle` | 1.0.15 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| `anstyle-parse` | 1.0.1 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| `anstyle-query` | 1.1.6 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| `anstyle-wincon` | 3.0.12 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| `anyhow` | 1.0.105 | MIT OR Apache-2.0 | https://github.com/dtolnay/anyhow |
| `arrayvec` | 0.7.9 | MIT OR Apache-2.0 | https://github.com/bluss/arrayvec |
| `async-compression` | 0.4.54 | MIT OR Apache-2.0 | https://github.com/Nullus157/async-compression |
| `atomic-waker` | 1.1.2 | Apache-2.0 OR MIT | https://github.com/smol-rs/atomic-waker |
| `autocfg` | 1.5.2 | Apache-2.0 OR MIT | https://github.com/cuviper/autocfg |
| `axum` | 0.8.9 | MIT | https://github.com/tokio-rs/axum |
| `axum-core` | 0.5.6 | MIT | https://github.com/tokio-rs/axum |
| `base64` | 0.23.1 | MIT OR Apache-2.0 | https://github.com/marshallpierce/rust-base64 |
| `bincode` | 1.3.3 | MIT | https://github.com/servo/bincode |
| `bit-set` | 0.11.1 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| `bit-set` | 0.8.0 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-set |
| `bit-vec` | 0.10.2 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| `bit-vec` | 0.8.0 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 | https://github.com/bitflags/bitflags |
| `blake3` | 1.8.9 | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | https://github.com/BLAKE3-team/BLAKE3 |
| `block-buffer` | 0.10.4 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| `borsh` | 1.9.0 | MIT OR Apache-2.0 | https://github.com/near/borsh-rs |
| `borsh-derive` | 1.9.0 | Apache-2.0 | https://github.com/near/borsh-rs |
| `bytes` | 1.12.2 | MIT | https://github.com/tokio-rs/bytes |
| `cc` | 1.14.0 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | https://github.com/rust-lang/cfg-if |
| `cfg_aliases` | 0.2.2 | MIT | https://github.com/katharostech/cfg_aliases |
| `clap` | 4.6.10 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| `clap_builder` | 4.6.10 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| `clap_derive` | 4.6.9 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| `clap_lex` | 1.1.2 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| `colorchoice` | 1.0.6 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| `compression-codecs` | 0.4.49 | MIT OR Apache-2.0 | https://github.com/Nullus157/async-compression |
| `compression-core` | 0.4.34 | MIT OR Apache-2.0 | https://github.com/Nullus157/async-compression |
| `config-derive` | 0.15.0 | MIT | https://github.com/bnjjj/twelf |
| `console` | 0.16.8 | MIT | https://github.com/console-rs/console |
| `const_format` | 0.2.37 | Zlib | https://github.com/rodrimati1992/const_format_crates/ |
| `const_format_proc_macros` | 0.2.37 | Zlib | https://github.com/rodrimati1992/const_format_crates/ |
| `constant_time_eq` | 0.6.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 | https://codeberg.org/cesarb/constant_time_eq |
| `convert_case` | 0.12.0 | MIT | https://github.com/rutrum/convert-case |
| `core_detect` | 1.0.0 | MIT/Apache-2.0 | https://github.com/thomcc/core_detect |
| `cpufeatures` | 0.2.17 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| `cpufeatures` | 0.3.2 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| `crc32fast` | 1.5.6 | MIT OR Apache-2.0 | https://github.com/srijs/rust-crc32fast |
| `crossbeam-deque` | 0.8.8 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| `crossbeam-epoch` | 0.9.21 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| `crossbeam-utils` | 0.8.23 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| `crypto-common` | 0.1.7 | MIT OR Apache-2.0 | https://github.com/RustCrypto/traits |
| `cssparser` | 0.36.0 | MPL-2.0 | https://github.com/servo/rust-cssparser |
| `cssparser-macros` | 0.6.1 | MPL-2.0 | https://github.com/servo/rust-cssparser |
| `deranged` | 0.5.9 | MIT OR Apache-2.0 | https://github.com/jhpratt/deranged |
| `derive_more` | 2.1.1 | MIT | https://github.com/JelteF/derive_more |
| `derive_more-impl` | 2.1.1 | MIT | https://github.com/JelteF/derive_more |
| `digest` | 0.10.7 | MIT OR Apache-2.0 | https://github.com/RustCrypto/traits |
| `displaydoc` | 0.2.7 | MIT OR Apache-2.0 | https://github.com/yaahc/displaydoc |
| `dtoa` | 1.0.11 | MIT OR Apache-2.0 | https://github.com/dtolnay/dtoa |
| `dtoa-short` | 0.3.5 | MPL-2.0 | https://github.com/upsuper/dtoa-short |
| `either` | 1.19.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/either |
| `emojis` | 0.9.1 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/rossmacarthur/emojis |
| `encode_unicode` | 1.0.0 | Apache-2.0 OR MIT | https://github.com/tormol/encode_unicode |
| `encoding_rs` | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | https://github.com/hsivonen/encoding_rs |
| `envy` | 0.4.2 | MIT | https://github.com/softprops/envy |
| `equivalent` | 1.0.3 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/equivalent |
| `errno` | 0.3.15 | MIT OR Apache-2.0 | https://github.com/lambda-fairy/rust-errno |
| `fancy-regex` | 0.16.2 | MIT | https://github.com/fancy-regex/fancy-regex |
| `fastrand` | 2.5.0 | Apache-2.0 OR MIT | https://github.com/smol-rs/fastrand |
| `find-msvc-tools` | 0.1.18 | MIT OR Apache-2.0 | https://github.com/rust-lang/cc-rs |
| `flate2` | 1.1.11 | MIT OR Apache-2.0 | https://github.com/rust-lang/flate2-rs |
| `fnv` | 1.0.7 | Apache-2.0 / MIT | https://github.com/servo/rust-fnv |
| `foldhash` | 0.2.0 | Zlib | https://github.com/orlp/foldhash |
| `form_urlencoded` | 1.2.3 | MIT OR Apache-2.0 | https://github.com/servo/rust-url |
| `fs2` | 0.4.3 | MIT/Apache-2.0 | https://github.com/danburkert/fs2-rs |
| `futures` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-channel` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-core` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-executor` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-io` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-macro` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-sink` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-task` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `futures-util` | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| `generic-array` | 0.14.7 | MIT | https://github.com/fizyk20/generic-array.git |
| `getrandom` | 0.4.4 | MIT OR Apache-2.0 | https://github.com/rust-random/getrandom |
| `hashbrown` | 0.12.3 | MIT OR Apache-2.0 | https://github.com/rust-lang/hashbrown |
| `hashbrown` | 0.17.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/hashbrown |
| `heck` | 0.4.1 | MIT OR Apache-2.0 | https://github.com/withoutboats/heck |
| `heck` | 0.5.0 | MIT OR Apache-2.0 | https://github.com/withoutboats/heck |
| `html-escape` | 0.3.1 | MIT | https://github.com/magiclen/html-escape |
| `http` | 1.6.0 | MIT OR Apache-2.0 | https://github.com/hyperium/http |
| `http-body` | 1.1.0 | MIT | https://github.com/hyperium/http-body |
| `http-body-util` | 0.1.5 | MIT | https://github.com/hyperium/http-body |
| `httparse` | 1.10.1 | MIT OR Apache-2.0 | https://github.com/seanmonstar/httparse |
| `httpdate` | 1.0.4 | MIT OR Apache-2.0 | https://github.com/pyfisch/httpdate |
| `hyper` | 1.13.1 | MIT | https://github.com/hyperium/hyper |
| `hyper-util` | 0.1.22 | MIT | https://github.com/hyperium/hyper-util |
| `icu_collections` | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `icu_locale_core` | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `icu_normalizer` | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `icu_normalizer_data` | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `icu_properties` | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `icu_properties_data` | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `icu_provider` | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `idna` | 1.1.0 | MIT OR Apache-2.0 | https://github.com/servo/rust-url/ |
| `idna_adapter` | 1.2.2 | Apache-2.0 OR MIT | https://github.com/hsivonen/idna_adapter |
| `include_dir` | 0.7.4 | MIT | https://github.com/Michael-F-Bryan/include_dir |
| `include_dir_macros` | 0.7.4 | MIT | https://github.com/Michael-F-Bryan/include_dir |
| `indexmap` | 1.9.3 | Apache-2.0 OR MIT | https://github.com/bluss/indexmap |
| `indexmap` | 2.15.0 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/indexmap |
| `inotify` | 0.11.5 | ISC | https://github.com/hannobraun/inotify-rs |
| `inotify-sys` | 0.1.8 | ISC | https://github.com/hannobraun/inotify-sys |
| `is_terminal_polyfill` | 1.70.2 | MIT OR Apache-2.0 | https://github.com/polyfill-rs/is_terminal_polyfill |
| `itertools` | 0.14.0 | MIT OR Apache-2.0 | https://github.com/rust-itertools/itertools |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | https://github.com/dtolnay/itoa |
| `konst` | 0.2.20 | Zlib | https://github.com/rodrimati1992/konst/ |
| `konst_macro_rules` | 0.2.19 | Zlib | https://github.com/rodrimati1992/konst/ |
| `kqueue` | 1.2.1 | MIT | https://gitlab.com/rust-kqueue/rust-kqueue |
| `kqueue-sys` | 1.1.2 | MIT | https://gitlab.com/rust-kqueue/rust-kqueue-sys |
| `lazy_static` | 1.5.1 | MIT OR Apache-2.0 | https://github.com/rust-lang-nursery/lazy-static.rs |
| `lexical-core` | 1.0.6 | MIT/Apache-2.0 | https://github.com/Alexhuszagh/rust-lexical |
| `lexical-parse-float` | 1.0.6 | MIT/Apache-2.0 | https://github.com/Alexhuszagh/rust-lexical |
| `lexical-parse-integer` | 1.0.6 | MIT/Apache-2.0 | https://github.com/Alexhuszagh/rust-lexical |
| `lexical-util` | 1.0.7 | MIT/Apache-2.0 | https://github.com/Alexhuszagh/rust-lexical |
| `lexical-write-float` | 1.0.6 | MIT/Apache-2.0 | https://github.com/Alexhuszagh/rust-lexical |
| `lexical-write-integer` | 1.0.6 | MIT/Apache-2.0 | https://github.com/Alexhuszagh/rust-lexical |
| `libc` | 0.2.191 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc |
| `linked-hash-map` | 0.5.6 | MIT/Apache-2.0 | https://github.com/contain-rs/linked-hash-map |
| `linux-raw-sys` | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://github.com/sunfishcode/linux-raw-sys |
| `litemap` | 0.8.3 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `log` | 0.4.35 | MIT OR Apache-2.0 | https://github.com/rust-lang/log |
| `lol_html` | 3.0.3 | BSD-3-Clause | https://github.com/cloudflare/lol-html |
| `matchit` | 0.8.4 | MIT AND BSD-3-Clause | https://github.com/ibraheemdev/matchit |
| `memchr` | 2.8.4 | Unlicense OR MIT | https://github.com/BurntSushi/memchr |
| `mime` | 0.3.18 | MIT OR Apache-2.0 | https://github.com/hyperium/mime |
| `minicbor` | 2.3.1 | BlueOak-1.0.0 | https://github.com/twittner/minicbor |
| `minicbor-derive` | 0.19.5 | BlueOak-1.0.0 | https://github.com/twittner/minicbor |
| `minifier` | 0.4.0 | MIT | https://github.com/GuillaumeGomez/minifier-rs |
| `minimal-lexical` | 0.2.1 | MIT/Apache-2.0 | https://github.com/Alexhuszagh/minimal-lexical |
| `miniz_oxide` | 0.9.1 | MIT OR Zlib OR Apache-2.0 | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `mio` | 1.2.6 | MIT | https://github.com/tokio-rs/mio |
| `multiversion_no_op` | 1.0.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/multiversion_no_op |
| `new_debug_unreachable` | 1.0.6 | MIT | https://github.com/mbrubeck/rust-debug-unreachable |
| `nom` | 7.1.3 | MIT | https://github.com/Geal/nom |
| `notify` | 8.2.2 | CC0-1.0 | https://github.com/notify-rs/notify.git |
| `notify-types` | 2.3.1 | MIT OR Apache-2.0 | https://github.com/notify-rs/notify.git |
| `num-conv` | 0.2.2 | MIT OR Apache-2.0 | https://github.com/jhpratt/num-conv |
| `objc2-core-foundation` | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://github.com/madsmtm/objc2 |
| `objc2-core-services` | 0.3.2 | Zlib OR Apache-2.0 OR MIT | https://github.com/madsmtm/objc2 |
| `once_cell` | 1.21.4 | MIT OR Apache-2.0 | https://github.com/matklad/once_cell |
| `once_cell_polyfill` | 1.70.2 | MIT OR Apache-2.0 | https://github.com/polyfill-rs/once_cell_polyfill |
| `pagefind` | 1.6.0 | MIT | https://github.com/Pagefind/pagefind |
| `pagefind_stem` | 1.0.0 | MIT |  |
| `path-slash` | 0.2.1 | MIT | https://github.com/rhysd/path-slash |
| `percent-encoding` | 2.3.2 | MIT OR Apache-2.0 | https://github.com/servo/rust-url/ |
| `phf` | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| `phf_codegen` | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| `phf_generator` | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| `phf_macros` | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| `phf_shared` | 0.13.1 | MIT | https://github.com/rust-phf/rust-phf |
| `pin-project-lite` | 0.2.19 | Apache-2.0 OR MIT | https://github.com/taiki-e/pin-project-lite |
| `plist` | 1.10.5 | MIT | https://github.com/ebarnard/rust-plist/ |
| `pori` | 0.0.0 | MIT | https://github.com/olson-sean-k/pori |
| `potential_utf` | 0.1.6 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `powerfmt` | 0.2.1 | MIT OR Apache-2.0 | https://github.com/jhpratt/powerfmt |
| `precomputed-hash` | 0.1.1 | MIT | https://github.com/emilio/precomputed-hash |
| `proc-macro-crate` | 3.5.0 | MIT OR Apache-2.0 | https://github.com/bkchr/proc-macro-crate |
| `proc-macro-error` | 1.0.4 | MIT OR Apache-2.0 | https://gitlab.com/CreepySkeleton/proc-macro-error |
| `proc-macro-error-attr` | 1.0.4 | MIT OR Apache-2.0 | https://gitlab.com/CreepySkeleton/proc-macro-error |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | https://github.com/dtolnay/proc-macro2 |
| `pulldown-cmark` | 0.13.6 | MIT | https://github.com/raphlinus/pulldown-cmark |
| `pulldown-cmark-escape` | 0.11.0 | MIT | https://github.com/raphlinus/pulldown-cmark |
| `quick-xml` | 0.42.0 | MIT | https://github.com/tafia/quick-xml |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | https://github.com/dtolnay/quote |
| `r-efi` | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | https://github.com/r-efi/r-efi |
| `rayon` | 1.12.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon |
| `rayon-core` | 1.13.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon |
| `regex` | 1.13.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex |
| `regex-automata` | 0.4.19 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex |
| `regex-syntax` | 0.8.12 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex |
| `rust-patch` | 0.1.3 | MIT OR Apache-2.0 | https://github.com/SenseLabsDE/rust-patch |
| `rust-patch-derive` | 0.1.3 | MIT OR Apache-2.0 | https://github.com/SenseLabsDE/rust-patch |
| `rustc-hash` | 2.1.5 | Apache-2.0 OR MIT | https://github.com/rust-lang/rustc-hash |
| `rustc_version` | 0.4.1 | MIT OR Apache-2.0 | https://github.com/djc/rustc-version-rs |
| `rustix` | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://github.com/bytecodealliance/rustix |
| `rustversion` | 1.0.23 | MIT OR Apache-2.0 | https://github.com/dtolnay/rustversion |
| `ryu` | 1.0.23 | Apache-2.0 OR BSL-1.0 | https://github.com/dtolnay/ryu |
| `same-file` | 1.0.6 | Unlicense/MIT | https://github.com/BurntSushi/same-file |
| `scopeguard` | 1.2.0 | MIT OR Apache-2.0 | https://github.com/bluss/scopeguard |
| `selectors` | 0.37.0 | MPL-2.0 | https://github.com/servo/stylo |
| `semver` | 1.0.28 | MIT OR Apache-2.0 | https://github.com/dtolnay/semver |
| `serde` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| `serde_path_to_error` | 0.1.20 | MIT OR Apache-2.0 | https://github.com/dtolnay/path-to-error |
| `serde_spanned` | 0.6.9 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `serde_urlencoded` | 0.7.1 | MIT/Apache-2.0 | https://github.com/nox/serde_urlencoded |
| `serde_yaml` | 0.8.26 | MIT OR Apache-2.0 | https://github.com/dtolnay/serde-yaml |
| `serde_yaml_ng` | 0.10.0 | MIT | https://github.com/acatton/serde-yaml-ng |
| `servo_arc` | 0.4.3 | MIT OR Apache-2.0 | https://github.com/servo/stylo |
| `sha-1` | 0.10.1 | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| `shlex` | 2.0.1 | MIT OR Apache-2.0 | https://github.com/comex/rust-shlex |
| `signal-hook-registry` | 1.4.9 | MIT OR Apache-2.0 | https://github.com/vorner/signal-hook |
| `simd-adler32` | 0.3.10 | MIT | https://github.com/mcountryman/simd-adler32 |
| `simdutf8` | 0.1.5 | MIT OR Apache-2.0 | https://github.com/rusticstuff/simdutf8 |
| `siphasher` | 1.0.5 | MIT OR Apache-2.0 | https://github.com/jedisct1/rust-siphash |
| `slab` | 0.4.12 | MIT | https://github.com/tokio-rs/slab |
| `smallvec` | 1.16.6 | MIT OR Apache-2.0 | https://github.com/smallvec/smallvec |
| `socket2` | 0.6.7 | MIT OR Apache-2.0 | https://github.com/rust-lang/socket2 |
| `stable_deref_trait` | 1.2.1 | MIT OR Apache-2.0 | https://github.com/storyyeller/stable_deref_trait |
| `strsim` | 0.11.1 | MIT | https://github.com/rapidfuzz/strsim-rs |
| `syn` | 1.0.109 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `syn` | 2.0.119 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `sync_wrapper` | 1.0.3 | Apache-2.0 | https://github.com/Actyx/sync_wrapper |
| `synstructure` | 0.14.0 | MIT | https://github.com/mystor/synstructure |
| `syntect` | 5.3.0 | MIT | https://github.com/trishume/syntect |
| `tempfile` | 3.27.0 | MIT OR Apache-2.0 | https://github.com/Stebalien/tempfile |
| `terminal_size` | 0.4.4 | MIT OR Apache-2.0 | https://github.com/eminence/terminal-size |
| `thiserror` | 1.0.69 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| `thiserror` | 2.0.21 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 1.0.69 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | 2.0.21 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| `tikv-jemalloc-sys` | 0.7.1+5.3.1-0-g81034ce1f1373e37dc865038e1bc8eeecf559ce8 | MIT/Apache-2.0 | https://github.com/tikv/jemallocator |
| `tikv-jemallocator` | 0.7.0 | MIT/Apache-2.0 | https://github.com/tikv/jemallocator |
| `time` | 0.3.55 | MIT OR Apache-2.0 | https://github.com/time-rs/time |
| `time-core` | 0.1.9 | MIT OR Apache-2.0 | https://github.com/time-rs/time |
| `time-macros` | 0.2.32 | MIT OR Apache-2.0 | https://github.com/time-rs/time |
| `tinystr` | 0.8.5 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `tinyvec` | 1.13.3 | Zlib OR Apache-2.0 OR MIT | https://github.com/Lokathor/tinyvec |
| `tokio` | 1.54.2 | MIT | https://github.com/tokio-rs/tokio |
| `tokio-macros` | 2.7.2 | MIT | https://github.com/tokio-rs/tokio |
| `tokio-stream` | 0.1.19 | MIT | https://github.com/tokio-rs/tokio |
| `tokio-util` | 0.7.20 | MIT | https://github.com/tokio-rs/tokio |
| `toml` | 0.5.11 | MIT/Apache-2.0 | https://github.com/toml-rs/toml |
| `toml` | 0.8.23 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `toml_datetime` | 0.6.11 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `toml_datetime` | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `toml_edit` | 0.22.27 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `toml_edit` | 0.25.22+spec-1.1.0 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `toml_parser` | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `toml_write` | 0.1.2 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `tower` | 0.5.3 | MIT | https://github.com/tower-rs/tower |
| `tower-layer` | 0.3.3 | MIT | https://github.com/tower-rs/tower |
| `tower-service` | 0.3.3 | MIT | https://github.com/tower-rs/tower |
| `tracing` | 0.1.45 | MIT | https://github.com/tokio-rs/tracing |
| `tracing-core` | 0.1.37 | MIT | https://github.com/tokio-rs/tracing |
| `twelf` | 0.15.0 | MIT | https://github.com/bnjjj/twelf |
| `two-face` | 0.5.3+bat-0.27.0 | MIT OR Apache-2.0 | https://codeberg.org/CosmicHarper/two-face |
| `typed-builder` | 0.23.2 | MIT OR Apache-2.0 | https://github.com/idanarye/rust-typed-builder |
| `typed-builder-macro` | 0.23.2 | MIT OR Apache-2.0 | https://github.com/idanarye/rust-typed-builder |
| `typenum` | 1.20.1 | MIT OR Apache-2.0 | https://github.com/paholg/typenum |
| `unicase` | 2.10.0 | MIT OR Apache-2.0 | https://github.com/seanmonstar/unicase |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/dtolnay/unicode-ident |
| `unicode-normalization` | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/unicode-rs/unicode-normalization |
| `unicode-segmentation` | 1.14.0 | MIT OR Apache-2.0 | https://github.com/unicode-rs/unicode-segmentation |
| `unicode-width` | 0.2.3 | MIT OR Apache-2.0 | https://github.com/unicode-rs/unicode-width |
| `unicode-xid` | 0.2.6 | MIT OR Apache-2.0 | https://github.com/unicode-rs/unicode-xid |
| `unsafe-libyaml` | 0.2.11 | MIT | https://github.com/dtolnay/unsafe-libyaml |
| `url` | 2.5.9 | MIT OR Apache-2.0 | https://github.com/servo/rust-url |
| `utf8_iter` | 1.1.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/utf8_iter |
| `utf8parse` | 0.2.2 | Apache-2.0 OR MIT | https://github.com/alacritty/vte |
| `utf_types` | 1.0.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/utf_types |
| `version_check` | 0.9.5 | MIT/Apache-2.0 | https://github.com/SergioBenitez/version_check |
| `walkdir` | 2.5.1 | Unlicense/MIT | https://github.com/BurntSushi/walkdir |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://github.com/bytecodealliance/wasi |
| `wax` | 0.7.0 | MIT | https://github.com/olson-sean-k/wax |
| `winapi` | 0.3.9 | MIT/Apache-2.0 | https://github.com/retep998/winapi-rs |
| `winapi-i686-pc-windows-gnu` | 0.4.0 | MIT/Apache-2.0 | https://github.com/retep998/winapi-rs |
| `winapi-util` | 0.1.11 | Unlicense OR MIT | https://github.com/BurntSushi/winapi-util |
| `winapi-x86_64-pc-windows-gnu` | 0.4.0 | MIT/Apache-2.0 | https://github.com/retep998/winapi-rs |
| `windows-link` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-link` | 0.2.1 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.61.2 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `winnow` | 0.7.15 | MIT | https://github.com/winnow-rs/winnow |
| `winnow` | 1.0.5 | MIT | https://github.com/winnow-rs/winnow |
| `writeable` | 0.6.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `yaml-rust` | 0.4.5 | MIT/Apache-2.0 | https://github.com/chyh1990/yaml-rust |
| `yoke` | 0.8.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `yoke-derive` | 0.8.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `zerofrom` | 0.1.8 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `zerofrom-derive` | 0.1.8 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `zerotrie` | 0.2.5 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `zerovec` | 0.11.9 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `zerovec-derive` | 0.11.7 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| `zlib-rs` | 0.6.10 | Zlib | https://github.com/trifectatechfoundation/zlib-rs |
| `zmij` | 1.0.23 | MIT | https://github.com/dtolnay/zmij |
