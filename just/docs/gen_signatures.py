# /// script
# requires-python = ">=3.12"
# ///
"""Generate crates/bela-py/src/core/signature/table.rs from SymPy.

The table holds SymPy's ``inspect.signature`` of the classes whose
signature bela can't derive from a native constructor:

- the function classes SymPy reads it from ``eval`` (every SymPy
  ``FunctionClass`` bela has, except those showing ``(*args)``, which
  bela's own ``Function.eval`` already gives);
- the Boolean functions, which bela doesn't make ``FunctionClass``es;
- ``Max``/``Min``/``MinMaxBase``, the number constants and
  ``ConditionSet``;
- the polys domains, whose native constructor is shared.

Each entry is keyed by the bela home ``module.qualname`` (the module bela
defines the class in, from the naming registry, not its SymPy-style
``__module__``) without the leading ``sympy_bela.``.

Runs under the project's ``.venv`` (which has SymPy and the built bela),
re-executing itself there if needed.

Usage: uv run just/docs/gen_signatures.py [--check]
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))





import collections
import contextlib
import importlib
import inspect
import io
import os
import pkgutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates" / "bela-py" / "src" / "core" / "signature" / "table.rs"
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'just'))
from just.coverage import _api_surface_rules as rules

PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")

EXTRA = [
    *(
        "sympy.logic.boolalg." + n
        for n in [
            "And",
            "BooleanFunction",
            "Equivalent",
            "Exclusive",
            "ITE",
            "Implies",
            "Nand",
            "Nor",
            "Or",
            "Xnor",
            "Xor",
        ]
    ),
    *(
        "sympy.functions.elementary.miscellaneous." + n
        for n in ("Max", "Min", "MinMaxBase")
    ),
    *(
        "sympy.core.numbers." + n
        for n in ("IntegerConstant", "RationalConstant", "NumberSymbol")
    ),
    "sympy.sets.conditionset.ConditionSet",
]

HEADER = """//! SymPy's signatures of the classes whose `inspect.signature` bela can't
//! derive from a native constructor: those SymPy reads from `eval` (the
//! built-in functions, `Mod`, the Boolean functions), and those whose
//! native constructor is shared or generic (the domains, ...); by bela
//! home `module.qualname`. Generated from SymPy's `inspect.signature`.

/// The parameter list of the class at `home`, if listed.
pub(super) fn lookup(home: &str) -> Option<&'static str> {
    SIGNATURES
        .iter()
        .find(|(_, homes)| homes.contains(&home))
        .map(|(sig, _)| *sig)
}

const SIGNATURES: &[(&str, &[&str])] = &["""


def bela_counterpart(sympy_home):
    """The bela object at SymPy's home path, else at the nearest package
    above it that re-exports the same SymPy object (the paths ``just
    api-surface`` compares); None if there is none."""
    mod, name = sympy_home.rsplit(".", 1)
    obj = getattr(importlib.import_module(mod), name)
    while mod:
        try:
            return getattr(
                importlib.import_module(mod.replace("sympy", "sympy_bela.sympy", 1)), name
            )
        except (ImportError, AttributeError):
            mod = mod.rpartition(".")[0]
            try:
                if getattr(importlib.import_module(mod), name, None) is not obj:
                    return None
            except ImportError:
                return None
    return None


def public_names(mod):
    """The module's ``__all__``, else the public names it defines (as
    ``just api-surface`` counts them)."""
    names = getattr(mod, "__all__", None)
    if names is not None:
        return [n for n in names if isinstance(n, str)]
    try:
        return rules.defined_names(Path(mod.__file__).read_text(encoding="utf-8"))
    except Exception:  # noqa: BLE001 - no source
        return []


def sympy_classes():
    """(home, class) of every class some public SymPy module exports, by
    the module that defines it."""
    import sympy

    seen = {}
    for info in pkgutil.walk_packages(sympy.__path__, "sympy."):
        parts = info.name.split(".")
        if any(
            p.startswith("_") or p in ("tests", "benchmarks", "testing") for p in parts
        ):
            continue
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                mod = importlib.import_module(info.name)
        except Exception:  # noqa: BLE001, S112 - optional dependencies
            continue
        for name in public_names(mod):
            obj = getattr(mod, name, None)
            if isinstance(obj, type) and obj.__module__.split(".")[0] == "sympy":
                seen.setdefault(f"{obj.__module__}.{obj.__qualname__}", obj)
    return seen


def homes():
    from sympy.core.function import FunctionClass
    from sympy.polys.domains.domain import Domain

    out = set(EXTRA)
    for home, cls in sympy_classes().items():
        if isinstance(cls, FunctionClass):
            if str(inspect.signature(cls)) != "(*args)":
                out.add(home)
        elif issubclass(cls, Domain):
            out.add(home)
    return out


def generate():
    import sympy_bela._sympy_bela as _r
    from sympy_bela._sympy_bela.polys.domains import Domain as NativeDomain

    # sorted by how many SymPy classes share a signature, then by it
    groups = collections.defaultdict(list)
    for home in sorted(homes()):
        mod, name = home.rsplit(".", 1)
        cls = getattr(importlib.import_module(mod), name)
        ours = bela_counterpart(home)
        if not isinstance(ours, type):
            continue
        if "polys.domains." in home and not issubclass(ours, NativeDomain):
            continue
        module = _r.naming._bela_module(ours)
        if not module.startswith("sympy_bela."):
            continue
        key = module[len("sympy_bela.") :] + "." + ours.__qualname__
        groups[str(inspect.signature(cls))].append(key)

    lines = [HEADER]
    for sig in sorted(groups, key=lambda s: (-len(groups[s]), s)):
        esc = sig.replace("\\", "\\\\").replace('"', '\\"')
        lines.append(f'    (\n        "{esc}",\n        &[')
        lines.extend(f'            "{h}",' for h in sorted(set(groups[sig])))
        lines.append("        ],\n    ),")
    lines.append("];\n")
    return rustfmt("\n".join(lines))


def rustfmt(text):
    """``text`` as ``cargo fmt`` leaves it."""
    proc = subprocess.run(
        ["rustfmt", "--edition", "2024", "--emit", "stdout"],
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        cwd=ROOT,
        check=True,
    )
    return proc.stdout


def main():
    try:
        import sympy  # noqa: F401
        import sympy_bela.sympy as sympy_bela  # noqa: F401
    except ImportError:
        if not PY.exists():
            sys.exit(f"{PY} not found: run `just setup` first")
        if os.environ.get("BELA_GEN_SIGNATURES_REEXEC"):
            # Already re-run under the venv: the import itself is broken.
            raise
        env = dict(os.environ, BELA_GEN_SIGNATURES_REEXEC="1")
        sys.exit(subprocess.call([str(PY), __file__, *sys.argv[1:]], env=env))
    text = generate()
    if "--check" in sys.argv[1:]:
        current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        if current != text:
            sys.exit(f"{OUT.relative_to(ROOT)} is stale: run `just gen-signatures`")
        print(f"{OUT.relative_to(ROOT)} is up to date")
        return
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
