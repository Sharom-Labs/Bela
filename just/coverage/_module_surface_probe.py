"""Child process of just/coverage/module_surface.py: runs in the project venv (which
has both SymPy and bela), imports every SymPy module and its bela twin,
classifies each public SymPy name the twin lacks, and writes the result as
JSON to the path given.

    python just/coverage/_module_surface_probe.py OUT.json [--native]

``--native`` measures bela without its generated re-export table
(``sympy_bela._reexports`` is stubbed before bela loads): what bela defines on
its own, which is what the table is generated from.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import contextlib
import importlib
import importlib.util
import io
import json
import os
import types
import warnings

from just.coverage._api_surface_rules import PRIMITIVES, defined_names

SKIP_PARTS = frozenset({"tests", "benchmarks", "conftest"})
CLASS_KEYS = ("a", "a_ext", "a_relocated", "b", "b_home", "c", "unresolved")


def discover() -> list[str]:
    """Every SymPy module on disk except tests, benchmarks and data dirs."""
    import sympy

    base = Path(sympy.__file__).parent
    mods = set()
    for f in base.rglob("*.py"):
        parts = list(f.relative_to(base).parts)
        stem = parts[-1][:-3]
        parts = parts[:-1] if stem == "__init__" else [*parts[:-1], stem]
        if any(p in SKIP_PARTS or not p.isidentifier() for p in parts):
            continue
        mods.add(".".join(["sympy", *parts]))
    return sorted(mods)


def quiet_import(name: str):
    """(module, error) with output and warnings swallowed."""
    with (
        warnings.catch_warnings(),
        contextlib.redirect_stdout(io.StringIO()),
        contextlib.redirect_stderr(io.StringIO()),
    ):
        warnings.simplefilter("ignore")
        try:
            return importlib.import_module(name), None
        except BaseException as e:  # noqa: BLE001 - SystemExit from shims too
            return None, f"{type(e).__name__}: {e}"


def twin(name: str) -> str:
    return "sympy_bela.sympy" + name[len("sympy") :]


def public(mod) -> set[str]:
    try:
        names = dir(mod)
    except Exception:  # noqa: BLE001 - a broken module __dir__
        names = list(vars(mod))
    return {n for n in names if isinstance(n, str) and not n.startswith("_")}


def has(mod, name: str) -> bool:
    with (
        warnings.catch_warnings(),
        contextlib.redirect_stdout(io.StringIO()),
    ):
        warnings.simplefilter("ignore")
        try:
            return hasattr(mod, name)
        except Exception:  # noqa: BLE001 - a broken __getattr__ is absence
            return False


def is_test_module(obj) -> bool:
    name = getattr(obj, "__name__", "")
    return isinstance(obj, types.ModuleType) and bool(
        SKIP_PARTS & set(str(name).split("."))
    )


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("out")
    p.add_argument("--native", action="store_true")
    args = p.parse_args()

    if args.native:
        stub = types.ModuleType("sympy_bela._reexports")
        stub.install = lambda module: None
        sys.modules["sympy_bela._reexports"] = stub

    # SymPy, fully imported (a module's dir() includes the submodules and
    # names other imports bind on it).
    sympy_mods, sympy_errors = {}, {}
    for name in discover():
        mod, err = quiet_import(name)
        if mod is None:
            sympy_errors[name] = err
        else:
            sympy_mods[name] = mod
    print(f"sympy: {len(sympy_mods)} modules", file=sys.stderr)

    # bela, fully loaded, with every twin imported.
    import sympy_bela.sympy as dialect

    dir(dialect)
    bela_mods, bela_missing, bela_errors = {}, [], {}
    for name in sympy_mods:
        t = twin(name)
        try:
            spec = importlib.util.find_spec(t)
        except (ImportError, ValueError):
            spec = None
        if spec is None:
            bela_missing.append(name)
            continue
        mod, err = quiet_import(t)
        if mod is None:
            bela_errors[name] = err
        else:
            bela_mods[name] = mod
    print(f"sympy_bela: {len(bela_mods)} twins", file=sys.stderr)

    # Where each SymPy object is bound (identity -> [(module, name)]), and
    # the names each SymPy module defines itself.
    bindings: dict[int, list[tuple[str, str]]] = {}
    for name, mod in sympy_mods.items():
        for n, v in list(vars(mod).items()):
            bindings.setdefault(id(v), []).append((name, n))
    defined: dict[str, set[str]] = {}

    def defines(module: str, n: str) -> bool:
        if module not in defined:
            path = getattr(sympy_mods.get(module), "__file__", None)
            try:
                src = Path(path).read_text(encoding="utf-8")
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", SyntaxWarning)
                    defined[module] = set(defined_names(src))
            except Exception:  # noqa: BLE001 - no source
                defined[module] = set()
        return n in defined[module]

    def native(module: str, n: str) -> bool:
        mod = bela_mods.get(module)
        return mod is not None and has(mod, n)

    def depth_key(binding):
        module, _ = binding
        return (module == "sympy", -module.count("."), module)

    def sympy_targets(obj, name: str, here: str):
        """SymPy bindings of ``obj`` other than ``here``, best first: its
        defining module, then modules defining the name, then deeper."""
        home = getattr(obj, "__module__", None)
        oname = getattr(obj, "__name__", None)
        out = [
            b
            for b in bindings.get(id(obj), ())
            if b[0] != here and not b[1].startswith("__")
        ]
        if isinstance(obj, PRIMITIVES):
            out = [b for b in out if b[1] == name]
        out.sort(
            key=lambda b: (
                not (b[0] == home and b[1] == oname),
                not defines(b[0], b[1]),
                *depth_key(b),
            )
        )
        return out

    def external_target(obj, name: str):
        """(module, attr) importing a non-SymPy object, or None: a public
        module binding it if there is one (``functools``, not
        ``_functools``), under the same name if possible."""
        import __future__

        import contextlib
        import functools
        import typing

        if isinstance(obj, __future__._Feature):
            return "__future__", name
        # Typing special forms can lack a defining-module attribute. Do
        # not route them through an optional package that happens to import them.
        for canonical in (typing, functools, contextlib):
            if name in vars(canonical) and vars(canonical)[name] is obj:
                return canonical.__name__, name
        home = getattr(obj, "__module__", None)
        oname = getattr(obj, "__name__", None)
        found = []
        if isinstance(home, str) and isinstance(oname, str):
            m = sys.modules.get(home)
            if m is not None and vars(m).get(oname) is obj:
                found.append((home, oname))
        for mname, m in list(sys.modules.items()):
            if m is None or mname.split(".")[0] in ("sympy", "sympy_bela", "py"):
                continue
            try:
                ns = vars(m)
            except TypeError:
                continue
            for attr in (name, oname):
                if isinstance(attr, str) and attr in ns and ns[attr] is obj:
                    found.append((mname, attr))
                    break
        if not found:
            return None

        def private(module):
            return any(p.startswith("_") for p in module.split("."))

        # Prefer the public defining module over an incidental alias.
        # E.g. pathlib only exposes itertools.chain on some Python versions.
        found.sort(
            key=lambda b: (
                private(b[0]),
                b[1] != name,
                b != (home, oname),
                len(b[0]),
                b[0],
            )
        )
        return found[0]

    records = []
    splits = []
    for name, smod in sympy_mods.items():
        rec = {
            "module": name,
            "status": "ok",
            "sympy_names": 0,
            "a": {},  # name -> target "module", "module:attr" or "module:"
            "a_ext": {},
            "a_relocated": {},
            "b": [],
            "b_home": {},  # name -> home SymPy module lacking it in bela
            "c": [],
            "unresolved": [],
        }
        names = {n for n in public(smod) if not is_test_module(getattr(smod, n, None))}
        rec["sympy_names"] = len(names)
        rec["names"] = sorted(names)
        records.append(rec)
        if name in bela_missing or name in bela_errors:
            # Classified as if the module existed empty: what a thin module
            # would get from the table (c_detail).
            rec["status"] = "missing" if name in bela_missing else "error"
            rec["c"] = sorted(names)
            tr = {k: type(v)() for k, v in rec.items() if k in CLASS_KEYS}
            rec["c_detail"] = tr
            mine = types.ModuleType(twin(name))
        else:
            tr = rec
            mine = bela_mods[name]
        present = public(mine)
        for n in sorted(names):
            if n in present or has(mine, n):
                continue
            obj = getattr(smod, n)
            if isinstance(obj, types.ModuleType):
                mname = obj.__name__
                if mname.split(".")[0] == "sympy":
                    t = twin(mname)
                    if mname in bela_mods:
                        tr["a"][n] = t + ":"
                    else:
                        tr["c"].append(n)
                else:
                    tr["a_ext"][n] = mname + ":"
                continue
            home = getattr(obj, "__module__", None)
            is_sympy = isinstance(home, str) and home.split(".")[0] == "sympy"
            if not is_sympy and not isinstance(obj, PRIMITIVES):
                tmod = getattr(type(obj), "__module__", "") or ""
                is_sympy = tmod.split(".")[0] == "sympy"
            here = defines(name, n) or (
                home == name and getattr(obj, "__name__", None) == n
            )
            cands = sympy_targets(obj, n, name)
            if not is_sympy and not (here and isinstance(obj, PRIMITIVES)):
                ext = external_target(obj, n)
                if ext is not None and ext[0].split(".")[0] != "sympy_bela":
                    tr["a_ext"][n] = ext[0] if ext[1] == n else f"{ext[0]}:{ext[1]}"
                    continue
            hits = [b for b in cands if native(b[0], b[1])]
            if hits:
                tmod, tattr = hits[0]
                target = twin(tmod) if tattr == n else f"{twin(tmod)}:{tattr}"
                (tr["a_relocated"] if here else tr["a"])[n] = target
                if len(hits) > 1:
                    objs = {}
                    for hm, ha in hits:
                        with contextlib.suppress(Exception):
                            objs.setdefault(id(getattr(bela_mods[hm], ha)), (hm, ha))
                    if len(objs) > 1:
                        splits.append(
                            {
                                "module": name,
                                "name": n,
                                "bindings": sorted(objs.values()),
                            }
                        )
                continue
            if here:
                tr["b"].append(n)
            elif cands:
                tr["b_home"][n] = cands[0][0]
            elif is_sympy:
                tr["b"].append(n)
            else:
                tr["unresolved"].append(n)
    out = {
        "native": args.native,
        "versions": {
            "sympy": sys.modules["sympy"].__version__,
            "python": sys.version.split()[0],
        },
        "sympy_import_errors": sympy_errors,
        "bela_missing": bela_missing,
        "bela_errors": bela_errors,
        "modules": records,
        "identity_splits": splits,
    }
    Path(args.out).write_text(json.dumps(out, indent=1, sort_keys=True), "utf-8")
    sys.stdout.flush()
    os._exit(0)  # skip interpreter teardown of hundreds of modules


if __name__ == "__main__":
    main()
