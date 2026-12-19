"""Append-only certificates for the hunt corpora.

`prefixes/<family>.json` is frozen: it pins the initial corpus as a byte
prefix (key `family`), plus the `family@batch` prefixes written before
batches got their own files. Each later append writes a new file,
`prefixes/<family>/<batch>.json`, that certifies exactly the bytes it
appended. Corpora merge with `merge=union`, so parallel appends from two
branches land as two contiguous blocks after their common base, and their
pins are two different files: the merge needs no hand resolution.

The check covers every byte of a corpus with exactly one certificate: the
frozen prefixes first, then disjoint batch blocks. A rewritten, removed or
unpinned row, or a deleted or edited pin file, fails it.
"""

import argparse
import hashlib
import json
import re

from .import_rows import DATA

BATCH = re.compile(r"[a-zA-Z0-9_-]+")


def pin_path(family, data=DATA):
    if not re.fullmatch(r"[a-z][a-z0-9_]*", family):
        raise ValueError(f"invalid hunt family: {family!r}")
    return data / "prefixes" / f"{family}.json"


def read_pins(path):
    pinned = json.loads(path.read_text(encoding="utf-8"))
    if path.stem not in pinned or any(
        key != path.stem and not key.startswith(path.stem + "@") for key in pinned
    ):
        raise ValueError(
            f"{path}: expected initial and optional batch pins for {path.stem}"
        )
    return pinned


def read_blocks(family, data=DATA):
    """Per-batch block pins: batch -> (byte count, first-row sha256, sha256)."""
    blocks = {}
    for path in sorted(pin_path(family, data).with_suffix("").glob("*")):
        pin = json.loads(path.read_text(encoding="utf-8"))
        if (
            path.suffix != ".json"
            or not BATCH.fullmatch(path.stem)
            or set(pin) != {"bytes", "first_row_sha256", "sha256"}
            or not isinstance(pin["bytes"], int)
            or pin["bytes"] <= 0
        ):
            raise ValueError(f"invalid batch pin: {path}")
        blocks[path.stem] = (pin["bytes"], pin["first_row_sha256"], pin["sha256"])
    return blocks


def verify_pinned_prefixes(payload, pinned):
    for key, (size, digest) in pinned.items():
        prefix = payload[:size]
        if len(prefix) != size or not prefix.endswith(b"\n") or _sha(prefix) != digest:
            raise ValueError(f"invalid frozen corpus prefix: {key}")
    return max(size for size, _ in pinned.values())


def coverage_gaps(payload, prefixes, blocks):
    """Byte ranges no certificate covers, after checking every certificate."""
    if b"\r\n" in payload or (payload and not payload.endswith(b"\n")):
        raise ValueError("corpus must have LF-terminated rows")
    end = cursor = verify_pinned_prefixes(payload, prefixes)
    starts, boundaries = {}, {len(payload)}
    while cursor < len(payload):
        stop = payload.index(b"\n", cursor) + 1
        starts.setdefault(_sha(payload[cursor:stop]), []).append(cursor)
        boundaries.add(cursor)
        cursor = stop
    spans = []
    for batch, (size, first, digest) in blocks.items():
        found = [
            start
            for start in starts.get(first, ())
            if start + size in boundaries
            and _sha(payload[start : start + size]) == digest
        ]
        if len(found) != 1:
            raise ValueError(f"invalid frozen corpus block: {batch}")
        spans.append((found[0], found[0] + size, batch))
    gaps, cursor = [], end
    for start, stop, batch in sorted(spans):
        if start < cursor:
            raise ValueError(f"overlapping corpus block: {batch}")
        if start > cursor:
            gaps.append((cursor, start))
        cursor = stop
    if cursor < len(payload):
        gaps.append((cursor, len(payload)))
    return gaps


def verify_family(family, data=DATA):
    """Raise unless every corpus row is covered by exactly one certificate."""
    payload = (data / f"{family}.jsonl").read_bytes()
    prefixes = read_pins(pin_path(family, data))
    if gaps := coverage_gaps(payload, prefixes, read_blocks(family, data)):
        raise ValueError(f"unpinned rows: {family} bytes {gaps}")


def append_pin(family, batch=None, *, data=DATA):
    path = pin_path(family, data)
    payload = (data / f"{family}.jsonl").read_bytes()
    if not payload.endswith(b"\n") or b"\r\n" in payload:
        raise ValueError("corpus must have LF-terminated rows")
    if batch is None:
        _write(path, {family: [len(payload), _sha(payload)]})
        return
    if not BATCH.fullmatch(batch):
        raise ValueError(f"invalid hunt batch: {batch!r}")
    prefixes, blocks = read_pins(path), read_blocks(family, data)
    if f"{family}@{batch}" in prefixes or batch in blocks:
        raise ValueError(f"prefix already exists: {family}@{batch}")
    gaps = coverage_gaps(payload, prefixes, blocks)
    if not gaps:
        raise ValueError("no new rows to pin")
    if len(gaps) > 1:
        raise ValueError(f"new rows in several places; pin each append: {gaps}")
    block = payload[slice(*gaps[0])]
    first = block[: block.index(b"\n") + 1]
    pin = {"bytes": len(block), "first_row_sha256": _sha(first), "sha256": _sha(block)}
    _write(path.with_suffix("") / f"{batch}.json", pin)


def freeze_family(family, payload):
    path = pin_path(family)
    if path.exists():
        raise ValueError(f"{family} already frozen")
    with (DATA / f"{family}.jsonl").open("xb") as file:
        file.write(payload)
    append_pin(family)


def _sha(data):
    return hashlib.sha256(data).hexdigest()


def _write(path, pin):
    path.parent.mkdir(exist_ok=True)
    # Exclusive creation: a certificate is never replaced.
    with path.open("x", encoding="utf-8", newline="\n") as file:
        file.write(json.dumps(pin, indent=2, sort_keys=True) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("family")
    parser.add_argument("--batch")
    args = parser.parse_args()
    append_pin(args.family, args.batch)


if __name__ == "__main__":
    main()
