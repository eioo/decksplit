# Third-party notices

DeckSplit's own source is MIT licensed; see `LICENSE`. This workspace depends on the pinned Rune
revision for its native UI and intentionally contains no `ref/` runtime dependency. No PartyDeck
code was copied into DeckSplit during M0/M1; M4 adapts PartyDeck's launch-command contract and
copies its KWin split-screen scripts with attribution recorded below.

## Rune

Source: <https://github.com/anomalyco/rune>, pinned revision
`711cf8162f4dd167c7c3a6d05b51ddc24c245e5d` (local audit checkout: `ref/rune/LICENSE`).
Rune is distributed under the MIT License. Rune's own
`THIRD_PARTY_NOTICES.md` lists third-party assets/libraries bundled by Rune; consult it and the
locked crate licenses when packaging a release artifact.

```text
MIT License

Copyright (c) 2026 Anomaly

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```


### PartyDeck runtime extraction (M4)

Source: PartyDeck `v0.8.7-f`, commit `f5168d47f6254d04127fbbcc4d5fd385e44bf24b` (MIT).

- `crates/decksplit-runtime/src/plan.rs` adapts the Gamescope/Bubblewrap command construction,
  environment and `/dev/input`/hidraw device-masking contract from `ref/partydeck/src/launch.rs`
  (`launch_cmds`, `host_bwrap`, `js_siblings`), modified into a pure plan, validation, supervision
  and harmless test CLI. Windows/Proton/UMU, Goldberg, Steam-runtime wrappers, general handler UI
  and game overlays were intentionally not copied.
- `crates/decksplit-runtime/assets/splitscreen_kwin.js` and
  `splitscreen_kwin_vertical.js` are copied verbatim from `ref/partydeck/res/` and embedded with
  `include_str!`. See `assets/PROVENANCE.md`.
- `crates/decksplit-runtime/src/kwin.rs` preserves the KWin DBus script start/stop command shape
  and the Gaming Mode `kwin_wayland` wrapper plan; DeckSplit's process supervision and sanitized
  logging are new code.

No `ref/` files are read or required at runtime.

## PartyDeck

Source: <https://github.com/partydeck/partydeck>, audited tag `v0.8.7-f`, commit
`f5168d47f6254d04127fbbcc4d5fd385e44bf24b` (local audit checkout: `ref/partydeck/LICENSE`).
PartyDeck is distributed under the MIT License. Its `COPYING.md` carries a separate GPL-3.0
notice for the bundled UMU Launcher; DeckSplit M1 redistributes neither PartyDeck binaries nor
UMU. If later milestones adapt PartyDeck runtime code, keep the relevant source-path, commit,
license and modification provenance with that code.

```text
The MIT License (MIT)

Copyright (c) 2026 wunner

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## Runtime downloader dependencies and Prism Launcher (post-M5)

DeckSplit does not bundle or redistribute Prism Launcher. In live mode, when no portable Prism
executable is present, the app may download the latest stable portable archive directly from the
official Prism Launcher GitHub releases (<https://github.com/PrismLauncher/PrismLauncher/releases>)
into the user's managed root. Prism Launcher is a separate project distributed under its own
license and third-party notices (see upstream; GPL-3.0-or-later); users obtain it directly from
upstream subject to those terms.

The post-M5 installer adds these locked crates (see `Cargo.lock` for exact versions, transitive
dependencies and checksums) used for HTTPS release lookup/download, gzip/tar extraction and
streaming SHA-256 verification:

- `ureq` 3.6.0 and `ureq-proto` 0.7.2 — MIT OR Apache-2.0.
- `rustls` 0.23.49 — Apache-2.0 OR ISC OR MIT; `aws-lc-rs` 1.20.0 (and `aws-lc-sys`) — ISC AND
  (Apache-2.0 OR ISC); `webpki-roots` 1.0.12 — CDLA-Permissive-2.0.
- `flate2` 1.1.11 — MIT OR Apache-2.0.
- `tar` 0.4.47 — MIT OR Apache-2.0.

DeckSplit's streaming SHA-256 helper in `crates/decksplit-platform/src/sha256.rs` is original code.
When packaging a release artifact, review `Cargo.lock`/crate license files for the full transitive
set, especially the `aws-lc-rs`/`aws-lc-sys` crypto and TLS stack.
