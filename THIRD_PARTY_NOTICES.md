# Third-party notices

LightUsher is free software under the GNU GPL v3 or later (see `LICENSE`). It is built from the open-source work below, each under its own
licence. Made by `scripts/third-party-notices.py`; run it again after changing a dependency.

## Data and fonts

- **Open Fixture Library** (open-fixture-library.org): the built-in fixture library (`src-tauri/engine/assets/open-fixture-library.zip`), MIT License.
- **GeoNames** (www.geonames.org): the towns that Building's set times search (`src-tauri/engine/assets/towns.zip`, made smaller by `scripts/towns.ts`), Creative Commons Attribution 4.0 (creativecommons.org/licenses/by/4.0).
- **Inter** (rsms/inter), the touch panels' typeface: SIL Open Font License 1.1, see `panel/firmware/tools/fonts/Inter-LICENSE.txt`.
- **Material Symbols Rounded** (Google), a subset for the panels' icons: Apache License 2.0, see `panel/firmware/tools/fonts/MaterialSymbols-LICENSE.txt`.

## Touch panel program (panel/firmware)

- **Arduino core for the ESP32** (espressif/arduino-esp32, through pioarduino's PlatformIO platform): LGPL 2.1 or later. The panel program is built from source in `panel/firmware` with PlatformIO, so anyone can rebuild it against a changed copy of the core, as the LGPL asks.
- **ESP-IDF** (Espressif) libraries used by that core: Apache License 2.0.
- **LovyanGFX 1.3.1** (lovyan03): MIT and BSD 2-Clause.
- **Adafruit GFX** 5x7 letters (Adafruit Industries), on the building hub's screen: BSD.
- **ZBOSS** (DSR Corporation and Espressif), the Zigbee stack in the building hub's program (`hub/firmware`, built the same way as the panels'): see `hub/ZBOSS-LICENSE.txt`.

## The Android app (android)

- **ZXing core 3.5.4** (github.com/zxing/zxing), which reads the QR code: Apache License 2.0, see `android/assets/ZXing-LICENSE.txt`.

## The window (front end)

- @tauri-apps/api 2.13.0: Apache-2.0 OR MIT
- qrcode-generator 2.0.4: MIT
- svelte 5.62.0: MIT
- @sveltejs/kit 2.70.4: MIT

Also used to build it, not shipped: Vite, TypeScript, svelte-check and the Tauri CLI (MIT or Apache 2.0).

## The app and engine (Rust crates)

531 crates, grouped by licence:

### MIT OR Apache-2.0

android_system_properties 0.1.7, anyhow 1.0.105, arrayvec 0.7.9, base64 0.21.7, base64 0.23.1, bitflags 1.3.2, bitflags 2.13.2, block-buffer 0.10.4, block-buffer 0.12.3, bumpalo 3.20.4, camino 1.2.6, cargo-platform 0.3.3, cc 1.15.0, cfg-expr 0.20.11, cfg-if 1.0.5, chrono 0.4.46, cookie 0.18.4, core-foundation 0.10.1, core-foundation 0.9.4, core-foundation-sys 0.8.7, core-graphics 0.25.0, core-graphics-types 0.2.0, core_detect 1.0.0, coreaudio-rs 0.13.0, cpufeatures 0.3.2, crc32fast 1.5.6, crossbeam-channel 0.5.17, crossbeam-utils 0.8.23, crypto-common 0.1.7, crypto-common 0.2.2, dasp_sample 0.11.0, deku 0.18.1, deku_derive 0.18.1, deranged 0.5.9, digest 0.10.7, digest 0.11.3, dirs 7.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, dtoa 1.0.11, dyn-clone 1.0.20, embed_plist 1.2.2, erased-serde 0.4.12, errno 0.3.15, esp-idf-part 0.6.0, esp-metadata-generated 0.5.3, espflash 4.7.0, fdeflate 0.3.7, field-offset 0.3.7, filetime 0.2.30, find-msvc-tools 0.1.18, flate2 1.1.11, foreign-types 0.5.0, foreign-types-macros 0.2.4, foreign-types-shared 0.3.1, form_urlencoded 1.2.3, futures-channel 0.3.34, futures-core 0.3.34, futures-executor 0.3.34, futures-io 0.3.34, futures-macro 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.2.17, getrandom 0.3.4, getrandom 0.4.4, gimli 0.34.1, glob 0.3.4, hashbrown 0.12.3, hashbrown 0.17.2, heck 0.5.0, html5ever 0.40.1, http 1.6.0, httparse 1.10.1, hybrid-array 0.4.16, iana-time-zone 0.1.65, iana-time-zone-haiku 0.1.2, ident_case 1.0.1, idna 1.1.0, image 0.25.10, ipnet 2.12.3, itoa 1.0.19, jni 0.21.1, jni 0.22.5, jni-macros 0.22.5, jni-sys 0.3.1, jni-sys 0.4.1, jni-sys-macros 0.4.1, js-sys 0.3.107, json-patch 5.0.0, jsonptr 0.8.2, keyboard-types 0.8.3, lazy_static 1.5.1, libc 0.2.192, lock_api 0.4.14, log 0.4.35, markup5ever 0.40.0, md-5 0.10.6, md-5 0.11.0, mime 0.3.18, minimal-lexical 0.2.1, ndk 0.9.0, ndk-context 0.1.1, ndk-sys 0.6.0+11769913, num-conv 0.2.2, num-derive 0.4.2, num-traits 0.2.19, once_cell 1.21.4, openssl-probe 0.2.2, osakit 0.3.1, parking_lot 0.12.5, parking_lot_core 0.9.12, percent-encoding 2.3.2, pkg-config 0.3.34, png 0.18.1, powerfmt 0.2.1, proc-macro-crate 3.5.0, proc-macro2 1.0.107, quote 1.0.47, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, reqwest 0.13.5, rosc 0.11.4, rustc_version 0.4.1, rustls-pki-types 1.16.0, rustls-platform-verifier 0.7.1, rustls-platform-verifier-android 0.2.0, rustversion 1.0.23, scopeguard 1.2.0, security-framework 3.7.0, security-framework-sys 2.17.0, semver 1.0.28, serde 1.0.230, serde-untagged 0.1.9, serde_core 1.0.230, serde_derive 1.0.230, serde_derive_internals 0.29.1, serde_json 1.0.157, serde_plain 1.0.2, serde_repr 0.1.21, serde_spanned 1.1.3, serde_with 3.25.0, serde_with_macros 3.25.0, serialize-to-javascript 0.1.2, serialize-to-javascript-impl 0.1.2, servo_arc 0.5.0, sha2 0.11.3, shlex 2.0.1, simdutf8 0.1.5, siphasher 1.0.5, smallvec 1.16.7, socket2 0.6.7, stable_deref_trait 1.2.1, string_cache 0.11.0, string_cache_codegen 0.11.2, swift-rs 1.0.9, syn 2.0.119, syn 3.0.10, system-configuration 0.8.0, system-configuration-sys 0.6.0, system-deps 7.0.8, system-deps 9.0.1, tao-macros 0.1.4, tar 0.4.47, tempfile 3.27.0, tendril 0.5.1, thiserror 1.0.69, thiserror 2.0.21, thiserror-impl 1.0.69, thiserror-impl 2.0.21, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, tokio-rustls 0.26.6, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_edit 0.25.22+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, tray-icon 0.27.0, typed-path 0.13.0, typeid 1.0.3, typenum 1.20.1, unicode-segmentation 1.14.0, unicode-width 0.1.14, url 2.5.9, version_check 0.9.5, wasm-bindgen 0.2.130, wasm-bindgen-futures 0.4.80, wasm-bindgen-macro 0.2.130, wasm-bindgen-macro-support 0.2.130, wasm-bindgen-shared 0.2.130, wasm-streams 0.5.0, web-sys 0.3.107, web-time 1.1.0, web_atoms 0.3.0, winapi 0.3.9, winapi-i686-pc-windows-gnu 0.4.0, winapi-x86_64-pc-windows-gnu 0.4.0, windows 0.54.0, windows 0.62.2, windows-collections 0.3.2, windows-core 0.54.0, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.60.2, windows-interface 0.59.3, windows-link 0.100.0, windows-link 0.101.0, windows-link 0.2.1, windows-numerics 0.3.1, windows-registry 0.101.0, windows-result 0.1.2, windows-result 0.101.0, windows-result 0.4.1, windows-strings 0.101.0, windows-strings 0.5.1, windows-sys 0.101.0, windows-sys 0.45.0, windows-sys 0.52.0, windows-sys 0.61.2, windows-targets 0.42.2, windows-targets 0.52.6, windows-threading 0.2.1, windows-version 0.1.7, windows_aarch64_gnullvm 0.42.2, windows_aarch64_gnullvm 0.52.6, windows_aarch64_msvc 0.42.2, windows_aarch64_msvc 0.52.6, windows_i686_gnu 0.42.2, windows_i686_gnu 0.52.6, windows_i686_gnullvm 0.52.6, windows_i686_msvc 0.42.2, windows_i686_msvc 0.52.6, windows_x86_64_gnu 0.42.2, windows_x86_64_gnu 0.52.6, windows_x86_64_gnullvm 0.42.2, windows_x86_64_gnullvm 0.52.6, windows_x86_64_msvc 0.42.2, windows_x86_64_msvc 0.52.6, xattr 1.7.0

### MIT

alsa-sys 0.3.1, atk 0.19.0, atk-sys 0.19.0, bitvec 1.1.1, block 0.1.6, block2 0.6.2, bytes 1.12.2, cairo-rs 0.22.11, cairo-sys-rs 0.22.9, cargo_metadata 0.23.1, cfb 0.14.0, cfg_aliases 0.2.2, combine 4.6.10, coremidi 0.8.0, coremidi-sys 3.2.1, darling 0.20.11, darling 0.24.1, darling_core 0.20.11, darling_core 0.24.1, darling_macro 0.20.11, darling_macro 0.24.1, derive_more 2.1.1, derive_more-impl 2.1.1, dlopen2 0.8.2, dlopen2_derive 0.4.3, dom_query 0.30.0, embed-resource 3.0.12, extended 0.1.0, funty 2.0.0, gdk 0.19.0, gdk-pixbuf 0.22.11, gdk-pixbuf-sys 0.22.9, gdk-sys 0.19.0, gdkwayland-sys 0.19.0, gdkx11 0.19.0, gdkx11-sys 0.19.0, generic-array 0.14.7, gio 0.22.11, gio-sys 0.22.11, glib 0.22.11, glib-macros 0.22.11, glib-sys 0.22.11, gobject-sys 0.22.9, gtk 0.19.0, gtk-sys 0.19.0, gtk3-macros 0.19.0, http-body 1.1.0, http-body-util 0.1.5, hyper 1.13.1, hyper-util 0.1.22, ico 0.6.0, infer 0.22.0, javascriptcore-rs 2.1.0, javascriptcore-rs-sys 2.1.0, libredox 0.1.25, memoffset 0.9.1, minisign-verify 0.3.2, mio 1.2.6, new_debug_unreachable 1.0.6, nix 0.26.4, nix 0.31.4, nix 0.32.0, nom 7.1.3, objc2 0.6.5, objc2-encode 4.1.0, objc2-foundation 0.3.2, pango 0.22.9, pango-sys 0.22.11, phf 0.14.0, phf_codegen 0.14.0, phf_generator 0.14.0, phf_macros 0.14.0, phf_shared 0.14.0, plist 1.10.5, precomputed-hash 0.1.1, quick-xml 0.42.0, radium 0.7.0, redox_syscall 0.5.18, redox_users 0.5.3, reed-solomon 0.2.1, rfd 0.18.0, schannel 0.1.31, schemars 0.8.22, schemars_derive 0.8.22, simd-adler32 0.3.10, slab 0.4.12, slip-codec 0.4.0, soup3 0.9.0, soup3-sys 0.9.0, strsim 0.11.1, strum 0.27.2, strum 0.28.0, strum_macros 0.27.2, strum_macros 0.28.0, synstructure 0.14.0, tap 1.0.1, tauri-winres 0.3.7, tokio 1.54.2, tokio-util 0.7.20, tower 0.5.3, tower-http 0.6.11, tower-layer 0.3.3, tower-service 0.3.3, tracing 0.1.45, tracing-core 0.1.37, try-lock 0.2.5, urlpattern 0.6.0, version-compare 0.2.2, vswhom 0.1.0, vswhom-sys 0.1.3, want 0.3.2, webkit2gtk 3.1.0, webkit2gtk-sys 3.1.0, webview2-com 0.39.1, webview2-com-macros 0.8.1, webview2-com-sys 0.39.1, winnow 1.0.5, winreg 0.56.0, wyz 0.5.1, x11 2.21.0, x11-dl 2.21.0, zip 9.10.0, zmij 1.0.23

### Apache-2.0 OR MIT

alsa 0.9.1, async-channel 2.5.0, atomic-waker 1.1.2, autocfg 1.5.2, bit-set 0.11.1, bit-vec 0.10.2, cargo_toml 1.0.1, cesu8 1.1.0, concurrent-queue 2.5.0, const-oid 0.10.3, ctor 1.0.15, dbus 0.9.12, equivalent 1.0.3, event-listener 5.4.2, event-listener-strategy 0.5.4, fastrand 2.5.0, idna_adapter 1.2.2, indexmap 1.9.3, indexmap 2.15.0, libappindicator 0.10.0, libappindicator-sys 0.10.0, libdbus-sys 0.2.7, link-section 0.19.5, muda 0.22.3, multiversion_no_op 1.0.0, no_std_io2 0.8.1, object 0.40.0, parking 2.2.1, pin-project-lite 0.2.19, rustc-hash 2.1.5, simd_cesu8 1.2.1, tauri 2.13.1, tauri-build 2.8.1, tauri-codegen 2.8.1, tauri-macros 2.8.1, tauri-plugin 2.8.1, tauri-plugin-dialog 2.9.0, tauri-plugin-fs 2.8.0, tauri-plugin-updater 2.14.1, tauri-plugin-window-state 2.5.1, tauri-runtime 2.13.1, tauri-runtime-wry 2.14.0, tauri-utils 2.11.1, utf8_iter 1.1.0, utf_types 1.0.0, uuid 1.29.3, window-vibrancy 0.8.1, wry 0.58.2, zeroize 1.9.2, zeroize_derive 1.5.0

### Zlib OR Apache-2.0 OR MIT

bytemuck 1.25.2, bytemuck_derive 1.12.1, dispatch2 0.3.1, objc2-app-kit 0.3.2, objc2-audio-toolbox 0.3.2, objc2-cloud-kit 0.3.2, objc2-core-audio 0.3.2, objc2-core-audio-types 0.3.2, objc2-core-data 0.3.2, objc2-core-foundation 0.3.2, objc2-core-graphics 0.3.2, objc2-core-image 0.3.2, objc2-core-location 0.3.2, objc2-core-text 0.3.2, objc2-exception-helper 0.1.1, objc2-io-surface 0.3.2, objc2-osa-kit 0.3.2, objc2-quartz-core 0.3.2, objc2-ui-kit 0.3.2, objc2-uniform-type-identifiers 0.3.2, objc2-user-notifications 0.3.2, objc2-web-kit 0.3.2

### MPL-2.0

cssparser 0.38.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.41.0, serialport 4.10.1, symphonia 0.5.5, symphonia-bundle-flac 0.5.5, symphonia-bundle-mp3 0.5.5, symphonia-codec-aac 0.5.5, symphonia-codec-pcm 0.5.5, symphonia-codec-vorbis 0.5.5, symphonia-core 0.5.5, symphonia-format-isomp4 0.5.5, symphonia-format-ogg 0.5.5, symphonia-format-riff 0.5.5, symphonia-metadata 0.5.5, symphonia-utils-xiph 0.5.5

### Unicode-3.0

icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7

### Unlicense OR MIT

aho-corasick 1.1.5, byteorder 1.5.1, byteorder-lite 0.1.0, csv 1.4.0, csv-core 0.1.13, memchr 2.8.4, same-file 1.0.6, walkdir 2.5.1, winapi-util 0.1.11

### Apache-2.0

cpal 0.16.0, miette 7.6.0, miette-derive 7.6.0, sync_wrapper 1.0.3, tao 0.38.0

### Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT

linux-raw-sys 0.12.1, rustix 1.1.7, wasi 0.11.1+wasi-snapshot-preview1, wasip2 1.0.4+wasi-0.2.12, wit-bindgen 0.57.1

### Apache-2.0 OR ISC OR MIT

hyper-rustls 0.27.11, rustls 0.23.49, rustls-native-certs 0.8.5

### BSD-3-Clause

alloc-no-stdlib 3.0.0, alloc-stdlib 0.3.0, subtle 2.6.1

### ISC

libloading 0.9.1, rustls-webpki 0.103.17, untrusted 0.9.0

### BSD-3-Clause OR Apache-2.0

moxcms 0.8.2, pxfm 0.2.2

### BSD-3-Clause OR MIT OR Apache-2.0

num_enum 0.7.6, num_enum_derive 0.7.6

### CC0-1.0 OR MIT-0 OR Apache-2.0

constant_time_eq 0.6.2, dunce 1.0.5

### MIT OR Apache-2.0 OR LGPL-2.1-or-later

r-efi 5.3.0, r-efi 7.2.0

### MIT OR Apache-2.0 OR Zlib

raw-window-handle 0.6.2, static_vcruntime 3.0.0

### MIT OR Zlib OR Apache-2.0

miniz_oxide 0.8.9, miniz_oxide 0.9.1

### Zlib

foldhash 0.2.0, zlib-rs 0.6.10

### (Apache-2.0 OR MIT) AND BSD-3-Clause

encoding_rs 0.8.44

### (MIT OR Apache-2.0) AND Unicode-3.0

unicode-ident 1.0.27

### 0BSD OR MIT OR Apache-2.0

adler2 2.0.1

### Apache-2.0  OR  MIT

fnv 1.0.7

### Apache-2.0 AND ISC

ring 0.17.14

### Apache-2.0 AND MIT

dpi 0.1.2

### Apache-2.0 OR BSL-1.0

ryu 1.0.23

### Apache-2.0 OR MIT OR BSL-1.0 OR CC0-1.0

parse_int 0.9.0

### Apache-2.0 WITH LLVM-exception

target-lexicon 0.13.5

### BSD-2-Clause OR MIT OR Apache-2.0

mach2 0.4.3

### BSD-3-Clause AND MIT

brotli 9.1.6

### BSD-3-Clause OR MIT

brotli-decompressor 6.4.2

### CDLA-Permissive-2.0

webpki-root-certs 1.0.12

### MIT  OR  Apache-2.0

io-kit-sys 0.4.1

### MIT OR GPL-3.0-only

unescaper 0.1.10
