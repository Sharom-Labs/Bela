"""Corrections to Rubi's rules, read from corrections.toml.

They are applied to the text of the rules before it is translated. Every
correction has to be found exactly once, so that none can be lost when Rubi's
source changes.
"""

from __future__ import annotations

import tomllib
from collections import defaultdict
from collections.abc import Callable
from pathlib import Path

DATA = Path(__file__).with_name("corrections.toml")


class CorrectionError(Exception):
    """A correction that doesn't fit the source."""


class Corrections:
    def __init__(self, data: dict) -> None:
        self.edits: dict[tuple[str, int], list[dict]] = defaultdict(list)
        self.left_out: dict[tuple[str, int], str] = {}
        for c in data.get("correction", []):
            self.edits[c["file"], c["rule"]].append(c)
        for entry in data.get("left_out", []):
            for rule in entry["rules"]:
                self.left_out[entry["file"], rule] = entry["contains"]
        self.unused = set(self.edits) | set(self.left_out)

    @classmethod
    def load(cls, path: Path = DATA) -> Corrections:
        return cls(tomllib.loads(path.read_text(encoding="utf-8")))

    def apply(
        self, file: str, cells: list[str], rules_in: Callable[[str], int]
    ) -> tuple[list[str], set[int]]:
        """The corrected cells of a file and the numbers of its rules that are
        left out."""
        corrected, left_out, first = [], set(), 1
        for cell in cells:
            count = rules_in(cell)
            for rule in range(first, first + count):
                key = file, rule
                for edit in self.edits.get(key, []):
                    cell = replace_once(cell, edit)
                if key in self.left_out:
                    if self.left_out[key] not in cell:
                        raise CorrectionError(f"{file} #{rule}: not the rule to leave out")
                    left_out.add(rule)
                self.unused.discard(key)
            if rules_in(cell) != count:
                raise CorrectionError(f"{file} #{first}: the corrected text isn't a rule")
            corrected.append(cell)
            first += count
        missing = sorted(rule for name, rule in self.unused if name == file)
        if missing:
            raise CorrectionError(f"{file}: no rules {missing}")
        return corrected, left_out

    def assert_all_used(self) -> None:
        if self.unused:
            raise CorrectionError(f"not found in the source: {sorted(self.unused)}")


def replace_once(cell: str, edit: dict) -> str:
    """The cell with the whole lines `before` replaced by `after`."""
    lines = [line.rstrip() for line in cell.split("\n")]
    before = edit["before"].rstrip("\n").split("\n")
    after = edit["after"].rstrip("\n").split("\n")
    at = [
        i for i in range(len(lines)) if lines[i : i + len(before)] == before
    ]
    if len(at) != 1:
        raise CorrectionError(
            f"{edit['file']} #{edit['rule']}: found {len(at)} times: {edit['before']}"
        )
    return "\n".join(lines[: at[0]] + after + lines[at[0] + len(before) :])


class ExtensionCorrections:
    """The corrections of the rules that extend Rubi, by the name of the rule:
    `[[extension]]` with `before` and `after`, with `added` for more rules that
    follow it, or with `left_out = true`. `[[credit]]` says who proposed a rule."""

    def __init__(self, data: dict) -> None:
        self.edits: dict[str, list[dict]] = defaultdict(list)
        for c in data.get("extension", []):
            self.edits[c["rule"]].append(c)
        self.credits: dict[str, str] = {
            c["rule"]: c["text"] for c in data.get("credit", [])
        }
        self.unused = set(self.edits) | set(self.credits)

    @classmethod
    def load(cls, path: Path = DATA) -> ExtensionCorrections:
        return cls(tomllib.loads(path.read_text(encoding="utf-8")))

    def apply(self, rule: str, text: str) -> str | None:
        """The corrected text of a rule; `None` for one that is left out."""
        self.unused.discard(rule)
        for edit in self.edits.get(rule, []):
            if edit.get("left_out"):
                return None
            if "added" in edit:
                text += "\n" + edit["added"]
            else:
                text = replace_once(text, {"file": "extension", **edit})
        return text

    def assert_all_used(self) -> None:
        if self.unused:
            raise CorrectionError(f"not found in the extension: {sorted(self.unused)}")
