# DeckSplit maintained legacy backend (M5)

This directory is a maintained copy of the v0.4.3 legacy backend from `ref/decksplit-v043/`
(`decksplit.py`, `decksplit4.py`, wizard/server generators, default Controlify profile and the
legacy tests). `ref/` remains untouched and is never a runtime dependency. The copy keeps the old
legacy `decksplit4.py launch`/manager path and tests working independently as the v4 fallback.

M5 adds `bridge.py`: an explicit-player, non-GUI bridge for the native session coordinator. It
also exposes `ensure-fullscreen` for one-time default fullscreen configuration (implemented in
`fullscreen.py`, preserving options/defaults and clean-start state) and `export-mrpack` (implemented
in the separate `mrpack.py` helper) for safe `.mrpack` export:

- accepts a validated offline alias/base ID/server/optional existing Prism account instead of
  inferring a name from a PartyDeck `HOME` profile;
- creates/reuses persistent player clones with the existing legacy `decksplit-<hash>` IDs and
  preserves existing v4 pack/player state;
- registers a pack without requiring a PartyDeck handler or `.pd2` setup for the native flow;
- holds one per-player lock across preparation, Prism launch and actual Java exit;
- emits versioned JSON events on stdout with human logs/child output on stderr and no secrets.

See [`BRIDGE-PROTOCOL.md`](BRIDGE-PROTOCOL.md) for the interface. `decksplit.py` remains a verbatim
legacy helper file above 500 lines to preserve old v4 launch parity; new bridge code is kept in the
separate `bridge.py` module. Legacy server-pack generation remains available for M8.

## Tests

```bash
cd backend
python3 -m unittest -v test_v4 test_serverpack   # 27 legacy tests, old launch intact
python3 -m unittest -v test_bridge test_mrpack test_fullscreen  # bridge, export and fullscreen tests
```

The bridge tests use temporary fixture roots with a fake Prism executable and fake `java` process;
they do not launch Minecraft or touch repository fixtures. Real Prism/account/fullscreen/Minecraft
behavior remains M5 hardware validation pending.
