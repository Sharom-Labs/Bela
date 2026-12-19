# /// script
# requires-python = ">=3.12"
# ///
"""Module surface: the public names of every SymPy module that its bela
twin (``sympy_bela.<same path>``) lacks, so ``from sympy.X.Y import name`` code
works on bela.

Compares ``dir()`` of every importable SymPy module (except files under
``tests``/``benchmarks``) with ``dir()`` of the matching ``sympy_bela`` module,
both packages fully imported, and classifies each missing public name:

  a          re-export: SymPy binds an object defined elsewhere, and bela
             has that object at a module where SymPy binds it too
  a_ext      re-export of a non-SymPy object (``reduce``, ``mpmath.mpf``)
  a_relocated  defined in this module in SymPy, but bela defines (or
             binds) the same object at another of SymPy's bindings
  b          defined in this module in SymPy, absent from bela: a real gap
  b_home     a re-export whose home module lacks the name in bela too (a
             gap at the home, counted there)
  c          the bela module is missing (or fails to import)
  unresolved a non-SymPy value with no importable origin (a leftover loop
             variable such as ``sympy.printing.c.k``)

Classes a, a_ext and a_relocated are closed by the generated table
``python/sympy_bela/_reexports_table.py``, which ``sympy_bela._reexports`` installs as
lazy module ``__getattr__``/``__dir__`` hooks: each name resolves on first
use to the object at its bela home, so identity matches SymPy's.

    uv run just/coverage/module_surface.py              # summary (with the table)
    uv run just/coverage/module_surface.py --native     # summary without the table
    uv run just/coverage/module_surface.py --write      # regenerate the table
    uv run just/coverage/module_surface.py --check      # guard: listed names present
    uv run just/coverage/module_surface.py --record     # append newly present names
    uv run just/coverage/module_surface.py --json PATH  # full detail
    uv run just/coverage/module_surface.py --gaps PATH  # (b) gaps by module, Markdown

The guard file ``tests/module_surface_present.txt`` lists ``module name``
pairs present in bela; it is append-only (``--record`` appends), and
``tests/py/package/test_module_surface.py`` checks every pair resolves.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import subprocess

from just.runtime.workspace_tmp import workspace_tempdir

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
PROBE = Path(__file__).resolve().parents[2] / "just/coverage/_module_surface_probe.py"
TABLE = ROOT / "python" / "sympy_bela" / "_reexports_table.py"
GUARD = ROOT / "tests" / "module_surface_present.txt"
CLASSES = ("a", "a_ext", "a_relocated", "b", "b_home", "c", "unresolved")
TABLE_CLASSES = ("a", "a_ext", "a_relocated")


def probe(native: bool) -> dict:
    with workspace_tempdir("bela-module-surface-") as tmp:
        out = Path(tmp) / "surface.json"
        cmd = [str(PY), str(PROBE), str(out)] + (["--native"] if native else [])
        env = dict(os.environ, MPLBACKEND="Agg", PYTHONUTF8="1")
        proc = subprocess.run(
            cmd, check=False, cwd=ROOT, env=env, stdin=subprocess.DEVNULL
        )
        if proc.returncode != 0 or not out.exists():
            sys.exit(f"module_surface: probe failed (exit {proc.returncode})")
        return json.loads(out.read_text(encoding="utf-8"))


def counts(data: dict) -> dict:
    total = {k: 0 for k in CLASSES}
    for r in data["modules"]:
        for k in CLASSES:
            total[k] += len(r[k])
    total["names"] = sum(r["sympy_names"] for r in data["modules"])
    total["missing"] = sum(total[k] for k in CLASSES)
    total["modules_with_gaps"] = sum(
        1 for r in data["modules"] if any(r[k] for k in CLASSES)
    )
    return total


def print_summary(data: dict, top: int) -> None:
    c = counts(data)
    label = "without the table" if data["native"] else "with the table"
    print(f"Module surface ({label}; SymPy {data['versions']['sympy']})")
    print(f"  SymPy modules imported: {len(data['modules'])}")
    print(f"  SymPy import failures:  {len(data['sympy_import_errors'])}")
    print(f"  public SymPy names:     {c['names']}")
    print(f"  missing on bela:       {c['missing']}")
    print(f"  modules with gaps:      {c['modules_with_gaps']}")
    for k in CLASSES:
        print(f"    {k:<12} {c[k]}")
    print(f"  missing bela modules:  {len(data['bela_missing'])}")
    print(f"  bela import errors:    {len(data['bela_errors'])}")
    print(f"  identity splits:        {len(data['identity_splits'])}")
    rows = sorted(
        data["modules"], key=lambda r: -sum(len(r[k]) for k in CLASSES if k != "c")
    )[:top]
    print(f"\nTop {top} modules by missing names (excluding missing modules):")
    for r in rows:
        n = {k: len(r[k]) for k in CLASSES}
        detail = " ".join(f"{k}={v}" for k, v in n.items() if v)
        print(f"  {r['module']:<55} {detail}")
    if data["bela_missing"]:
        print("\nMissing bela modules:")
        for m in data["bela_missing"]:
            print(f"  {m}")
    for m, err in data["bela_errors"].items():
        print(f"  error {m}: {err[:100]}")


def write_table(data: dict) -> int:
    lines = [
        '"""Generated by ``uv run just/coverage/module_surface.py --write``; do not edit.',
        "",
        "Public names each SymPy module binds that its bela twin doesn't",
        "define itself, and where bela has each object, as ``name=target``",
        "strings: ``module`` (the same name), ``module:attr`` (another name)",
        "or ``module:`` (the module itself). ``sympy_bela._reexports`` parses a",
        "module's strings when first needed (strings load fast, keeping",
        '``import sympy_bela`` cheap)."""',
        "",
        "TABLE = {",
    ]
    entries = 0
    for r in data["modules"]:
        names = {}
        for k in TABLE_CLASSES:
            names.update(r[k])
            # A module bela lacks: what its thin twin would re-export.
            names.update(r.get("c_detail", {}).get(k, {}))
        if not names or r["module"] == "sympy":
            continue  # the root's names are guarded to be exactly SymPy's
        key = "sympy_bela" + r["module"][len("sympy") :]
        items = [f'"{n}={names[n]}",' for n in sorted(names)]
        entries += len(items)
        one = f'    "{key}": ({items[0]}),'
        if len(items) == 1 and len(one) <= 88:  # as ruff formats it
            lines.append(one)
        else:
            lines.append(f'    "{key}": (')
            lines.extend(f"        {item}" for item in items)
            lines.append("    ),")
    lines.append("}")
    TABLE.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    return entries


def present_pairs(data: dict) -> set[tuple[str, str]]:
    """(SymPy module, name) pairs bela has: SymPy's public names minus the
    missing ones."""
    # The probe reports only what is missing; it records the public names
    # it compared in "sympy_names" as a count, so ask it for the full list.
    out = set()
    for r in data["modules"]:
        missing = set()
        for k in CLASSES:
            missing |= set(r[k])
        out |= {(r["module"], n) for n in r.get("names", []) if n not in missing}
    return out


def read_guard() -> list[tuple[str, str]]:
    if not GUARD.exists():
        return []
    pairs = []
    for line in GUARD.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            module, name = line.split()
            pairs.append((module, name))
    return pairs


def main() -> None:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("--native", action="store_true", help="measure without the table")
    p.add_argument("--write", action="store_true", help="regenerate the table")
    p.add_argument("--check", action="store_true", help="guard listed names")
    p.add_argument("--record", action="store_true", help="append present names")
    p.add_argument("--json", metavar="PATH", help="write full detail as JSON")
    p.add_argument("--gaps", metavar="PATH", help="write (b) gaps as Markdown")
    p.add_argument("--top", type=int, default=25, help="rows in the top list")
    args = p.parse_args()
    if not PY.exists():
        sys.exit(f"module_surface: {PY} missing; run `just build-ext` first")
    data = probe(native=args.native or args.write)
    if args.write:
        print(f"wrote {write_table(data)} entries to {TABLE.relative_to(ROOT)}")
        data = probe(native=False)
    print_summary(data, args.top)
    if args.json:
        Path(args.json).write_text(
            json.dumps(data, indent=1, sort_keys=True) + "\n", encoding="utf-8"
        )
    if args.gaps:
        write_gaps(data, Path(args.gaps))
    if args.check or args.record:
        guard(data, record=args.record)


def write_gaps(data: dict, path: Path) -> None:
    rows = []
    for r in data["modules"]:
        b = list(r["b"])
        if r["status"] == "ok" and b:
            rows.append((r["module"], b))
    rows.sort(key=lambda row: (-len(row[1]), row[0]))
    out = ["| module | (b) | names |", "|---|---:|---|"]
    for module, b in rows:
        shown = ", ".join(f"`{n}`" for n in b[:12]) + (" ..." if len(b) > 12 else "")
        out.append(f"| `{module}` | {len(b)} | {shown} |")
    path.write_text("\n".join(out) + "\n", encoding="utf-8")


def guard(data: dict, record: bool) -> None:
    present = present_pairs(data)
    listed = read_guard()
    lost = [pair for pair in listed if pair not in present]
    if lost:
        print(f"\nmodule_surface: {len(lost)} guarded name(s) went missing:")
        for module, name in lost[:50]:
            print(f"  {module} {name}")
        sys.exit(1)
    new = sorted(present - set(listed))
    if record and new:
        with GUARD.open("a", encoding="utf-8", newline="\n") as f:
            if not listed:
                f.write(
                    "# SymPy module public names present on the bela twin.\n"
                    "# Append-only (`just module-surface --record`); see\n"
                    "# just/coverage/module_surface.py.\n"
                )
            f.writelines(f"{m} {n}\n" for m, n in new)
        print(f"\nmodule_surface: recorded {len(new)} newly present name(s)")
    else:
        print(f"\nmodule_surface: {len(listed)} guarded names present; {len(new)} new")


if __name__ == "__main__":
    main()
