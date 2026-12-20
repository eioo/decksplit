# Third-party notices

DeckSplit's own source is MIT licensed; see `LICENSE`. This workspace depends on the pinned Rune
revision for its native UI and intentionally contains no `ref/` runtime dependency. No PartyDeck
code was copied into DeckSplit during M0/M1; the findings below preserve attribution for the
reference projects and for the later runtime-extraction milestones.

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
