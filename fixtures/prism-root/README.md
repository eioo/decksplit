# Synthetic Prism fixture root

This directory is a deterministic, synthetic root for DeckSplit M2 read-only catalog
tests and local demonstration. It contains no real user data, accounts or worlds.

Set `DECKSPLIT_ROOT=fixtures/prism-root` or pass `--root fixtures/prism-root` to open
the app against it. For tests that save native preferences or launch the fixture Prism
stand-in, copy the whole directory to a temporary location first:

```bash
cp -a fixtures/prism-root /tmp/decksplit-m2-root
DECKSPLIT_ROOT=/tmp/decksplit-m2-root ./target/debug/decksplit-app
```

Included cases:

- `fabulously-optimized-main` and `fabulously-optimized-copy`: duplicate display names
  disambiguated by stable instance ID; the first has a PNG icon.
- `tekkit-main`: NeoForge pack with a custom PNG icon and unknown Controlify
  metadata (never guessed from the name).
- `renamed-base`: folder ID differs from the display name in `instance.cfg`.
- `decksplit-generated-1`: excluded by the generated `decksplit-` prefix.
- `legacy-player-pack`: excluded because it is registered as a generated player ID in
  `decksplit-v4.json`.
- `not-started-base`: valid base instance with no Prism launch marker; Play stays blocked until it has been launched once.
- `invalid-json`: malformed `mmc-pack.json`, reported as a skipped-instance issue.
- `PrismLauncher/PrismLauncher`: harmless executable stand-in used only to exercise
  portable-executable detection and launch behavior; it starts no game and modifies
  nothing.
