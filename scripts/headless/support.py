"""Shared helpers for DeckSplit headless scripted checks."""

from __future__ import annotations

import hashlib
import json
import os
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = Path(__file__).resolve().parent
FIXTURE_ROOT = ROOT / "fixtures/prism-root"
CONTROLLER_FIXTURES = ROOT / "fixtures/controllers"


def dir_digest(path: Path) -> dict[str, str]:
    entries: dict[str, str] = {}
    for item in sorted(path.rglob("*")):
        rel = str(item.relative_to(path))
        if item.is_symlink():
            entries[rel] = "symlink:" + os.readlink(item)
        elif item.is_file():
            entries[rel] = hashlib.sha256(item.read_bytes()).hexdigest()
    return entries


def controller_serial_fingerprint(bus: int, vendor: int, product: int, unique: str) -> str:
    kind = "unique" if len(unique.split(":")) == 6 else "serial"
    material = (
        f"decksplit-controller-v1\0{kind}\0{bus:04x}\0{vendor:04x}\0"
        f"{product:04x}\0{unique}"
    )
    return hashlib.sha256(material.encode()).hexdigest()


def controller_port_fingerprint(
    bus: int, vendor: int, product: int, version: int, name: str, phys: str
) -> str:
    material = (
        f"decksplit-controller-v1\0port\0{bus:04x}\0{vendor:04x}\0"
        f"{product:04x}\0{version:04x}\0{name}\0{phys}"
    )
    return hashlib.sha256(material.encode()).hexdigest()


DECK_SERIAL_FINGERPRINT = controller_serial_fingerprint(3, 0x28DE, 0x1205, "deck-builtin-serial")
XBOX_SERIAL_FINGERPRINT = controller_serial_fingerprint(3, 0x045E, 0x0B13, "xbox-a1-serial")
PORT_FINGERPRINT = controller_port_fingerprint(
    3, 0x2DC8, 0x3106, 0x0110, "8BitDo Ultimate", "usb-6-1/input0"
)


def live_players() -> list[dict[str, str]]:
    return [
        {"id": "player-kalle", "display_name": "Kalle", "offline_alias": "Kalle"},
        {"id": "player-alina", "display_name": "Alina", "offline_alias": "Alina"},
    ]


def write_live_prefs(root: Path, kind: str) -> None:
    bindings: list[dict[str, str]] = []
    if kind == "remembered" or kind == "virtual":
        bindings = [
            {
                "fingerprint_kind": "serial",
                "fingerprint": DECK_SERIAL_FINGERPRINT,
                "player_id": "player-kalle",
                "label": "Steam Deck Controller",
            },
            {
                "fingerprint_kind": "serial",
                "fingerprint": XBOX_SERIAL_FINGERPRINT,
                "player_id": "player-alina",
                "label": "Xbox Wireless Controller",
            },
        ]
    elif kind == "conflict":
        bindings = [
            {
                "fingerprint_kind": "serial",
                "fingerprint": DECK_SERIAL_FINGERPRINT,
                "player_id": "player-kalle",
                "label": "Steam Deck Controller",
            },
            {
                "fingerprint_kind": "serial",
                "fingerprint": DECK_SERIAL_FINGERPRINT,
                "player_id": "player-alina",
                "label": "Steam Deck Controller",
            },
        ]
    elif kind == "port":
        bindings = [
            {
                "fingerprint_kind": "port",
                "fingerprint": PORT_FINGERPRINT,
                "player_id": "player-kalle",
                "label": "8BitDo Ultimate",
            }
        ]
    elif kind == "kalle_only":
        bindings = [
            {
                "fingerprint_kind": "serial",
                "fingerprint": DECK_SERIAL_FINGERPRINT,
                "player_id": "player-kalle",
                "label": "Steam Deck Controller",
            }
        ]
    elif kind == "empty":
        bindings = []
    else:
        raise AssertionError(f"unknown preseed kind {kind}")
    prefs = {
        "schema_version": 1,
        "players": live_players(),
        "controller_bindings": bindings,
        "pack_preferences": {},
    }
    path = root / "decksplit-native.json"
    path.write_text(json.dumps(prefs, indent=2) + "\n")
    path.chmod(0o600)


def replace_fixture_file(target: Path, source: Path) -> None:
    temporary = target.with_suffix(target.suffix + ".tmp")
    shutil.copyfile(source, temporary)
    os.replace(temporary, target)


class Tree:
    def __init__(self, path: Path) -> None:
        self.raw = json.loads(path.read_text())
        self.elements = self.raw["elements"]
        self.viewport = self.raw["viewport"]
        self.scale = self.raw["scale"]

    def element(self, key: str):
        for element in self.elements:
            if element.get("key") == key:
                return element
        return None

    def has_key(self, key: str) -> bool:
        return self.element(key) is not None

    def focused_key(self):
        for element in self.elements:
            if element.get("focused"):
                return element.get("key")
        return None

    def text_matches(self, predicate) -> bool:
        return any(predicate(element.get("text", "")) for element in self.elements if element.get("text"))

    def has_text(self, text: str) -> bool:
        return self.text_matches(lambda value: value == text)

    def has_text_containing(self, needle: str) -> bool:
        return self.text_matches(lambda value: needle in value)

    def dialog_keys(self):
        return [element.get("key") for element in self.elements if element.get("role") == "dialog"]

    def label_contains(self, key: str, needle: str) -> bool:
        element = self.element(key)
        return element is not None and needle in element.get("label", "")


def assert_true(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def element(tree: Tree, key: str):
    found = tree.element(key)
    assert_true(found is not None, f"missing element key {key!r}")
    return found


def check(condition: bool, message: str) -> None:
    assert_true(condition, message)


def text_of(el) -> str:
    return el.get("text") or el.get("label") or ""


def rect_of(tree: Tree, key: str):
    return element(tree, key)["rect"]
