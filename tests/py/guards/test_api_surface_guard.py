"""Guard of ``just api-surface``: every public SymPy name listed in
``api_surface_conforming.txt`` (``module:name``, append-only) still
conforms in bela: present at the same path, with the same kind,
signature, MRO and public members. One run of the probe (in a child
process, as ``just api-surface`` runs it) over all of SymPy."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


from just.coverage import api_surface
from just.coverage._api_surface_rules import GAP_CATEGORIES

LIST = Path(__file__).parents[1] / "api_surface_conforming.txt"


def listed() -> list[str]:
    lines = LIST.read_text(encoding="utf-8").splitlines()
    return [s for s in (line.strip() for line in lines) if s and not s.startswith("#")]


def test_listed_names_still_conform():
    data = api_surface.collect(None, timeout=300)
    issues = {}
    for r in data["modules"]:
        for e in r["names"]:
            gaps = [
                i["category"] for i in e["issues"] if i["category"] in GAP_CATEGORIES
            ]
            issues[f"{r['module']}:{e['name']}"] = gaps
    regressed = {}
    for entry in listed():
        gaps = issues.get(entry, ["not_compared"])
        if gaps:
            regressed[entry] = gaps
    assert not regressed, (
        f"{len(regressed)} listed names no longer conform: "
        + ", ".join(f"{k} {v}" for k, v in sorted(regressed.items())[:50])
    )
