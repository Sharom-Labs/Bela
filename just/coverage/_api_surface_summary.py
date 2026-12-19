"""Terminal summary and identity attachment for just/coverage/api_surface.py."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from collections import Counter

from just.coverage._api_surface_rules import (
    CATEGORIES,
    EXTRA_CATEGORY,
    GAP_CATEGORIES,
    top_level,
)

# Short column headers for the per-module table.
SHORT = {
    "missing_module": "mod",
    "bela_import_error": "imp",
    "missing_name": "name",
    "kind_mismatch": "kind",
    "signature_mismatch": "sig",
    "init_signature_mismatch": "isig",
    "init_signature_hidden": "hsig",
    "mro_mismatch": "mro",
    "missing_members": "mem",
    "identity_split": "ident",
    "sympy_object": "spy",
    "signature_unavailable": "sig?",
    EXTRA_CATEGORY: "extra",
}
COMPARED = ("ok", "bela_missing", "bela_import_error")


def attach_identity(records: list[dict], splits: list) -> None:
    """Mark every location outside the largest partition of a split."""
    index = {(r["module"], e["name"]): e for r in records for e in r.get("names", [])}
    for parts in splits:
        canonical = parts[0][0]
        for group in parts[1:]:
            for loc in group:
                entry = index.get(tuple(loc.rsplit(".", 1)))
                if entry is not None:
                    entry["issues"].append(
                        {"category": "identity_split", "canonical": canonical}
                    )


def has_gap(entry: dict) -> bool:
    return any(i["category"] in GAP_CATEGORIES for i in entry["issues"])


def tally(records: list[dict]):
    """(per-group Counter of names/gaps/categories, overall Counter)."""
    groups: dict[str, Counter] = {}
    total: Counter = Counter()
    for r in records:
        if r["status"] not in COMPARED:
            continue
        g = groups.setdefault(top_level(r["module"]), Counter())
        extras = r.get("extra_names", [])
        for c in (g, total):
            c[EXTRA_CATEGORY] += len(extras)
            c["extra_in_all"] += sum(e["in_all"] for e in extras)
        for e in r["names"]:
            cats = {i["category"] for i in e["issues"]}
            for c in (g, total):
                c["names"] += 1
                c["gaps"] += has_gap(e)
                c.update(cats)
                c["members"] += sum(
                    i.get("count", 0)
                    for i in e["issues"]
                    if i["category"] == "missing_members"
                )
    return groups, total


def _pct(n: int, d: int) -> str:
    return f"{100 * n / d:5.1f}" if d else "    -"


def print_summary(data: dict, top: int) -> None:
    records = data["modules"]
    v = data.get("versions", {})
    print(f"API surface: SymPy {v.get('sympy', '?')} vs bela {v.get('sympy_bela', '?')}")
    status = Counter(r["status"] for r in records)
    print(
        f"modules: {len(records)} walked; "
        + ", ".join(f"{k} {status[k]}" for k in sorted(status))
        + f"; deprecated {sum(r['deprecated'] for r in records)}"
    )
    groups, total = tally(records)
    n, gaps = total["names"], total["gaps"]
    print(
        f"names: {n} compared; conforming {n - gaps} ({_pct(n - gaps, n).strip()}%);"
        f" with gaps {gaps}"
    )
    homes = {
        e.get("home") for r in records if r["status"] in COMPARED for e in r["names"]
    }
    gap_homes = {
        e.get("home")
        for r in records
        if r["status"] in COMPARED
        for e in r["names"]
        if has_gap(e)
    }
    homes.discard(None)
    gap_homes.discard(None)
    print(
        f"distinct classes/functions: {len(homes)}; with gaps at some location"
        f" {len(gap_homes)}"
    )
    print("\nnames per category (a name can be in several):")
    for c in CATEGORIES:
        extra = f"  ({total['members']} members)" if c == "missing_members" else ""
        info = "  [info, not a gap]" if c not in GAP_CATEGORIES else ""
        print(f"  {c:<24} {total[c]:>6}{extra}{info}")

    print(
        f"  {EXTRA_CATEGORY:<24} {total[EXTRA_CATEGORY]:>6}"
        f"  ({total['extra_in_all']} in __all__)  [per module: bela-only names]"
    )

    print("\nper top-level module (sorted by names with gaps):")
    cols = [SHORT[c] for c in (*CATEGORIES, EXTRA_CATEGORY)]
    head = f"{'module':<18} {'names':>6} {'gaps':>6} {'ok%':>5} " + " ".join(
        f"{h:>5}" for h in cols
    )
    print(head)
    print("-" * len(head))
    for g in sorted(groups, key=lambda k: (-groups[k]["gaps"], k)):
        c = groups[g]
        print(
            f"{g:<18} {c['names']:>6} {c['gaps']:>6} "
            f"{_pct(c['names'] - c['gaps'], c['names'])} "
            + " ".join(f"{c[cat]:>5}" for cat in (*CATEGORIES, EXTRA_CATEGORY))
        )
    print(
        "columns: "
        + ", ".join(f"{SHORT[c]}={c}" for c in (*CATEGORIES, EXTRA_CATEGORY))
    )

    failed = [r for r in records if r["status"] in ("sympy_import_error", "timeout")]
    if failed:
        print(f"\nSymPy modules not importable here ({len(failed)}, not counted):")
        for r in failed:
            error = (r.get("error") or "").strip().split("\n")[0]
            print(f"  {r['module']}: {r['status']} {error[:80]}")

    missing = [r for r in records if r["status"] != "ok" and r["status"] in COMPARED]
    missing.sort(key=lambda r: (-len(r["names"]), r["module"]))
    print(
        f"\ntop {top} missing/broken bela modules by public names ({len(missing)} total):"
    )
    for r in missing[:top]:
        print(f"  {len(r['names']):>5}  {r['bela_module']}  [{r['status']}]")

    extra = [r for r in records if r.get("extra_names")]
    extra.sort(key=lambda r: (-len(r["extra_names"]), r["module"]))
    print(
        f"\ntop {top} bela modules by extra (bela-only) public names"
        f" ({len(extra)} modules):"
    )
    for r in extra[:top]:
        names = r["extra_names"]
        star = sum(e["in_all"] for e in names)
        shown = ", ".join(e["name"] for e in names[:6])
        more = ", ..." if len(names) > 6 else ""
        print(
            f"  {len(names):>5}  {r['bela_module']}  [{star} in __all__]  {shown}{more}"
        )

    # One row per class object, under its defining location (re-exports of
    # the same class repeat the same gap).
    by_home = {}
    for r in records:
        for e in r["names"]:
            for i in e["issues"]:
                if i["category"] == "missing_members":
                    loc = e.get("home") or f"{r['module']}.{e['name']}"
                    by_home[loc] = max(by_home.get(loc, 0), i["count"])
    classes = sorted(
        ((c, loc) for loc, c in by_home.items()), key=lambda t: (-t[0], t[1])
    )
    print(f"\ntop {top} classes by missing public members ({len(classes)} classes):")
    for count, loc in classes[:top]:
        print(f"  {count:>5}  {loc}")
