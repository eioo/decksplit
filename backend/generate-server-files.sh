#!/usr/bin/env bash
set -euo pipefail
here="$(cd -- "$(dirname -- "$0")" && pwd)"
if [[ -f "$here/v4/serverpack.py" ]]; then
    exec python3 "$here/v4/serverpack.py" --root "$here" "$@"
fi
exec python3 "$here/serverpack.py" "$@"
