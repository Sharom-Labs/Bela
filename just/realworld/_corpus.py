"""Convert every source into items under target/realworld/corpus/ (local only).

Per source: `<source>.jsonl` holds runnable items, `<source>.skipped.jsonl`
holds one line per unrunnable item with its reason, and `manifest.json`
counts converted, runnable and skipped-by-reason items. Stack Overflow items
are CC BY-SA and flagged `redistributable: false`; the corpus directory lives
under target/ and is never committed.
"""

from __future__ import annotations

import hashlib
import json
import random
import time
from collections import Counter
from pathlib import Path

from just.realworld import _sources

ROOT = Path(__file__).resolve().parents[2]
CORPUS = ROOT / "target/realworld/corpus"
SOURCES = ("stack", "marimo", "stackoverflow", "fricas", "reduce", "fungrim", "known_good")


def convert(datasets: Path, problems: Path, out: Path = CORPUS) -> dict:
    out.mkdir(parents=True, exist_ok=True)
    files, counts, status = {}, {}, {}

    def sink(source):
        if source not in files:
            files[source] = (
                (out / f"{source}.jsonl").open("w", encoding="utf-8"),
                (out / f"{source}.skipped.jsonl").open("w", encoding="utf-8"),
            )
            counts[source] = {"converted": 0, "runnable": 0, "skipped": Counter()}
        return files[source]

    def take(items):
        for item in items:
            runnable, skipped = sink(item["source"])
            c = counts[item["source"]]
            c["converted"] += 1
            if "skip" in item:
                c["skipped"][item["skip"]] += 1
                skipped.write(json.dumps({k: item[k] for k in ("id", "origin", "licenses", "skip")}) + "\n")
            else:
                c["runnable"] += 1
                runnable.write(json.dumps(item, sort_keys=True) + "\n")
            yield item

    started = time.time()
    for item in take(_sources.stack(datasets / "the-stack-sympy")):
        o = item["origin"]
        status[(o["repo"], o["path"])] = "skipped: " + item["skip"] if "skip" in item else "runnable"
    for _ in take(_sources.marimo(datasets / "the-stack-sympy-marimo", status)):
        pass
    for _ in take(_sources.stackoverflow(datasets / "stackexchange/stackoverflow-sympy")):
        pass
    for _ in take(_sources.problems(problems, ROOT / "tests/corpora/known_good.jsonl")):
        pass
    for a, b in files.values():
        a.close()
        b.close()
    manifest = {
        "created": started,
        "seconds": round(time.time() - started, 1),
        "sources": {
            s: {**c, "skipped": dict(c["skipped"].most_common())} for s, c in counts.items()
        },
        "totals": {
            "converted": sum(c["converted"] for c in counts.values()),
            "runnable": sum(c["runnable"] for c in counts.values()),
        },
        "non_redistributable_sources": ["stackoverflow"],
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1), encoding="utf-8")
    return manifest


def load(sources=None, *, out: Path = CORPUS, only=None, sample=None, seed="realworld-v1"):
    """Runnable items, filtered; `sample` draws a seeded subset per source in
    proportion to its size (at least one item from each)."""
    if not (out / "manifest.json").is_file():
        raise SystemExit("no corpus: run `just realworld convert` first")
    chosen = []
    for source in sources or SOURCES:
        path = out / f"{source}.jsonl"
        if not path.is_file():
            continue
        with path.open(encoding="utf-8") as stream:
            items = [json.loads(line) for line in stream if line.strip()]
        if only is not None:
            items = [i for i in items if i["id"] in only]
        chosen.append(items)
    if sample is not None:
        total = sum(map(len, chosen)) or 1
        picked = []
        for items in chosen:
            want = max(1, round(sample * len(items) / total)) if items else 0
            key = lambda i: hashlib.sha256(f"{seed}:{i['id']}".encode()).hexdigest()
            picked.append(sorted(items, key=key)[:want])
        chosen = picked
    flat = [i for items in chosen for i in items]
    random.Random(seed).shuffle(flat)  # interleave sources in the run order
    return flat
