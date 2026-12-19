# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Audit collected Clippy diagnostics on PH5 changes against merged main.

Collection caps lint severity at warn so inherited deny-level lints cannot stop
analysis before the PH5 packages are checked. This audit fails on every warning
on changed lines, every unmapped generated diagnostic and every compiler error.
Unchanged-line diagnostics are retained in the report, not silently suppressed.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import difflib
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/ph5"


def changed_lines(diff):
    changed = {}
    path = None
    for line in diff.splitlines():
        if line.startswith("+++ b/"):
            path = line[6:]
            changed.setdefault(path, set())
        elif line.startswith("+++ "):
            path = None
        elif path and (match := re.match(r"@@ .* \+(\d+)(?:,(\d+))? @@", line)):
            start, length = int(match[1]), int(match[2] or 1)
            changed[path].update(range(start, start + length))
    return changed


def source_location(filename, line):
    path = Path(filename)
    if not path.is_absolute():
        path = ROOT / path
    path = path.resolve()
    if not path.is_file():
        return None
    posix = path.as_posix()  # rustc's paths: '/' separators on every OS
    if "/ops_source/" in posix:
        owner = re.search(r"/build/(bela-native-[\w-]+)-[0-9a-f]+/out/", posix)
        if not owner:
            return None
        source = (
            ROOT
            / "crates"
            / owner[1]
            / "src/ops"
            / posix.split("/ops_source/", 1)[1]
        )
        if not source.is_file():
            return None
        # Generated operation sources can have injected imports and rewritten
        # context calls. Only exact matching source lines establish ancestry.
        original, generated = (
            source.read_text(encoding="utf-8").splitlines(),
            path.read_text(encoding="utf-8").splitlines(),
        )
        for block in difflib.SequenceMatcher(
            None, original, generated, autojunk=False
        ).get_matching_blocks():
            if block.b <= line - 1 < block.b + block.size:
                return source.relative_to(ROOT).as_posix(), block.a + line - block.b
        return source.relative_to(ROOT).as_posix(), None
    try:
        return path.relative_to(ROOT).as_posix(), line
    except ValueError:
        return None


def audit(messages, changed):
    introduced, inherited = [], []
    for message in messages:
        if message.get("level") not in {"warning", "error"}:
            continue
        primary = [span for span in message.get("spans", []) if span.get("is_primary")]
        locations = [
            source_location(span["file_name"], line)
            for span in primary
            for line in range(span["line_start"], span["line_end"] + 1)
        ]
        new = (
            message["level"] == "error"
            or not primary
            or any(
                location is None
                or (
                    location[0] in changed
                    and (location[1] is None or location[1] in changed[location[0]])
                )
                for location in locations
            )
        )
        record = {
            "code": message.get("code"),
            "message": message["message"],
            "locations": locations,
            "rendered": message.get("rendered"),
        }
        (introduced if new else inherited).append(record)
    return introduced, inherited


def main():
    base = subprocess.check_output(
        ["git", "merge-base", "HEAD", "main"], cwd=ROOT, text=True,
        encoding="utf-8",
    ).strip()
    diff = subprocess.check_output(
        ["git", "diff", "--unified=0", base, "--", "crates"], cwd=ROOT, text=True,
        encoding="utf-8",
    )
    messages = []
    for line in (OUT / "family-rust-lint-collect.log").read_text(encoding="utf-8").splitlines():
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        if record.get("reason") == "compiler-message":
            messages.append(record["message"])
    if not messages:
        raise RuntimeError(
            "no compiler diagnostics collected; refusing an empty lint audit"
        )
    new, inherited = audit(messages, changed_lines(diff))
    report = {
        "base": base,
        "head": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True,
            encoding="utf-8",
        ).strip(),
        "introduced": new,
        "inherited": inherited,
    }
    (OUT / "changed-lint.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8", newline="\n")
    for diagnostic in new:
        print(diagnostic["rendered"] or diagnostic["message"])
    print(
        f"PH5 lint: {len(new)} changed/unmapped diagnostics; {len(inherited)} inherited diagnostics recorded"
    )
    return bool(new)


if __name__ == "__main__":
    raise SystemExit(main())
