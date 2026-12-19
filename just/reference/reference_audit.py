# /// script
# requires-python = ">=3.12"
# ///
"""Pytest plugin: audit an older SymPy reference cache against fresh answers.

Load it with ``-p reference_audit`` on a refresh run of the cache-enabled
tests. Every reference the tests ask for is computed the current way (fresh
SymPy state, two seeds; see tests/py/support/reference_cache.py) and looked up in
an older cache, keyed by that cache's identity. One JSON line per case goes
to $BELA_REFERENCE_AUDIT_OUT/<pid>.jsonl:

    {"case": ..., "fresh": ..., "old": [distinct old values], "stable": bool}

Settings (environment):
    BELA_REFERENCE_AUDIT_OLD_DIR   older cache directories (os.pathsep-
                                    separated; read only)
    BELA_REFERENCE_AUDIT_OLD_CODE  sha256 of that cache's reference_cache.py
    BELA_REFERENCE_AUDIT_OLD_SCHEMA  its SCHEMA (default 1)
    BELA_REFERENCE_AUDIT_OUT       output directory

Summarize the output with ``uv run just/reference/reference_audit.py <out dir>``.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json
import os


def pytest_configure(config):
    import reference_cache

    old_dirs = [
        Path(d) for d in os.environ["BELA_REFERENCE_AUDIT_OLD_DIR"].split(os.pathsep)
    ]
    old_code = os.environ["BELA_REFERENCE_AUDIT_OLD_CODE"]
    old_schema = int(os.environ.get("BELA_REFERENCE_AUDIT_OLD_SCHEMA", "1"))
    out = Path(os.environ["BELA_REFERENCE_AUDIT_OUT"])
    out.mkdir(parents=True, exist_ok=True)
    log = out / f"{os.getpid()}.jsonl"
    original = reference_cache.ReferenceCache.expected

    def expected(self, case, compute):
        before = len(self.events)
        value = original(self, case, compute)
        engines = [e["engine"] for e in self.events[before:]]
        identity = {**self.identity, "schema": old_schema, "cache_code": old_code}
        key = reference_cache.digest({"identity": identity, "case": case})
        old = []
        for old_dir in old_dirs:
            try:
                entry = json.loads((old_dir / f"{key}.json").read_text("utf-8"))
            except (OSError, ValueError):
                continue
            if entry.get("value") not in old:
                old.append(entry.get("value"))
        with log.open("a", encoding="utf-8") as f:
            f.write(
                json.dumps(
                    {
                        "case": case,
                        "fresh": value if isinstance(value, str) else repr(value),
                        "old": old,
                        "stable": reference_cache.UNSTABLE not in engines,
                    }
                )
                + "\n"
            )
        return value

    reference_cache.ReferenceCache.expected = expected


def summarize(directory):
    rows = []
    for path in Path(directory).glob("*.jsonl"):
        rows += [
            json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()
        ]
    unstable = [r for r in rows if not r["stable"]]
    compared = [r for r in rows if r["old"]]
    changed = [r for r in compared if r["stable"] and r["old"] != [r["fresh"]]]
    print(f"{len(rows)} reference computations; {len(compared)} found in the old cache")
    print(f"{len(unstable)} not reproducible across fresh seeds (not cached):")
    for r in unstable:
        print("  ", json.dumps(r["case"])[:300])
        print("     old:  ", [v[:200] for v in r["old"]])
    print(f"{len(changed)} old entries that differ from the fresh answer:")
    for r in changed:
        print("  ", json.dumps(r["case"])[:300])
        print("     old:  ", [v[:200] for v in r["old"]])
        print("     fresh:", r["fresh"][:200])


if __name__ == "__main__":
    summarize(sys.argv[1])
