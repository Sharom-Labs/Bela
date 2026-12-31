"""Child process of just/coverage/api_surface.py: runs in the project venv (which has
both SymPy and bela), imports each module, and streams one JSON record per
module on stdout as ``@@API <json>`` lines (anything else on stdout is noise
from imported modules and is ignored by the parent).

    python just/coverage/_api_surface_probe.py [--module P] [--skip M ...]
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import contextlib
import importlib
import json
import warnings

from just.coverage import _api_surface_rules as rules

OUT = sys.stdout
MARK = "@@API "


def emit(record: dict) -> None:
    OUT.write(MARK + json.dumps(record, sort_keys=True) + "\n")
    OUT.flush()


def discover(prefix: str | None) -> list[str]:
    import sympy

    base = Path(sympy.__file__).parent
    mods = set()
    for f in base.rglob("*.py"):
        name = rules.module_name(f.relative_to(base).as_posix())
        if name and (not prefix or name == prefix or name.startswith(prefix + ".")):
            mods.add(name)
    return sorted(mods)


def import_module(name: str):
    """(module, error-string, deprecated) with all output and warnings captured."""
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            mod = importlib.import_module(name)
            err = None
        except BaseException as e:  # noqa: BLE001 - SystemExit from shims too
            mod, err = None, f"{type(e).__name__}: {e}"
    deprecated = any("Deprecat" in type(w.message).__name__ for w in caught)
    return mod, err, deprecated


def bela_import(name: str):
    """(module, status, error) where status is ok/missing/error."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            return importlib.import_module(name), "ok", None
        except ModuleNotFoundError as e:
            if e.name and (name == e.name or name.startswith(e.name + ".")):
                return None, "missing", str(e)
            return None, "error", f"{type(e).__name__}: {e}"
        except BaseException as e:  # noqa: BLE001
            return None, "error", f"{type(e).__name__}: {e}"


def public_names(mod) -> tuple[str, list[str]]:
    all_ = getattr(mod, "__all__", None)
    if all_ is not None:
        return "__all__", sorted({n for n in all_ if isinstance(n, str)})
    try:
        src = Path(mod.__file__).read_text(encoding="utf-8")
        return "defined", rules.defined_names(src)
    except Exception:  # noqa: BLE001 - no source / syntax we can't parse
        return "defined", []


def sympy_has_submodule(package: str, name: str) -> bool:
    """Whether SymPy's module ``package`` has a submodule ``name``."""
    import importlib.util

    try:
        return importlib.util.find_spec(f"{package}.{name}") is not None
    except Exception:  # noqa: BLE001 - not a package, or a broken parent
        return False


def extra_entries(mod, smod) -> list[dict]:
    """The bela module's public names that SymPy's same module lacks."""
    exempt = rules.exempt_attrs(smod, lambda n: sympy_has_submodule(mod.__name__, n))
    pairs = rules.extra_names(
        rules.dir_names(mod),
        rules.dir_names(smod),
        getattr(mod, "__all__", None),
        getattr(smod, "__all__", None),
        exempt,
    )
    out = []
    for n, in_all in pairs:
        try:
            kind = rules.kind_of(getattr(smod, n))
        except Exception:  # noqa: BLE001 - __all__ lists a name it lacks
            kind = "absent"
        out.append({"name": n, "kind": kind, "in_all": in_all})
    return out


def compare_callable(kind, a, b, issues):
    sa, sb = rules.signature_of(a), rules.signature_of(b)
    sb = rules.without_bela_option(getattr(a, "__name__", ""), sb)
    if sa is None or sb is None:
        side = (
            "both"
            if sa is None and sb is None
            else ("sympy" if sa is None else "sympy_bela")
        )
        issues.append({"category": "signature_unavailable", "side": side})
    elif sa != sb:
        cat = "init_signature_mismatch" if kind == "class" else "signature_mismatch"
        if kind == "class":
            own = rules.constructor_signature(b)
            if own == sa:
                cat = "init_signature_hidden"
            elif own is not None and not sb:
                sb = own  # inspect showed (); report the real native one
        issues.append(
            {
                "category": cat,
                "sympy": rules.format_signature(sa),
                "sympy_bela": rules.format_signature(sb),
                "differs_in": rules.signature_diff(sa, sb),
            }
        )


def compare_class(a, b, issues):
    diff = rules.compare_mro(
        rules.mro_names(a, "sympy"), rules.mro_names(b, "sympy_bela")
    )
    if diff:
        issues.append({"category": "mro_mismatch", **diff})
    missing = rules.missing_members(a, b)
    if missing:
        issues.append(
            {"category": "missing_members", "count": len(missing), "members": missing}
        )


def shared_callable(obj) -> bool:
    """Whether ``obj`` is a builtin's or another library's class or
    function (``int``, ``math.gcd``, ``itertools.product``): SymPy's module
    re-exports it, so bela's sharing it is not exporting SymPy's object."""
    if rules.kind_of(obj) not in ("class", "function"):
        return False
    mod = getattr(obj, "__module__", None)
    return isinstance(mod, str) and mod.split(".")[0] != "sympy"


def from_sympy(obj) -> bool:
    """Whether ``obj`` is real SymPy's own class or function. bela's classes
    carry SymPy's ``__module__`` too, so look the name up in that module."""
    if rules.kind_of(obj) not in ("class", "function"):
        return False
    mod = getattr(obj, "__module__", None)
    if not (isinstance(mod, str) and mod.split(".")[0] == "sympy"):
        return False
    found = sys.modules.get(mod)
    for part in getattr(obj, "__qualname__", "").split("."):
        found = getattr(found, part, None)
    return found is obj


def compare_name(name, a, smod, smod_status, issues):
    """Compare sympy object ``a`` with the same name in bela module ``smod``.
    Returns the bela object (or None)."""
    if smod_status == "missing":
        issues.append({"category": "missing_module"})
        return None
    if smod_status == "error":
        issues.append({"category": "bela_import_error"})
        return None
    try:
        b = getattr(smod, name)
    except AttributeError:
        issues.append({"category": "missing_name"})
        return None
    except Exception as e:  # noqa: BLE001 - lazy __getattr__ that breaks
        issues.append({"category": "missing_name", "error": f"{type(e).__name__}: {e}"})
        return None
    ka, kb = rules.kind_of(a), rules.kind_of(b)
    if (b is a and rules.identity_matters(a) and not shared_callable(a)) or from_sympy(
        b
    ):
        issues.append({"category": "sympy_object"})
    if ka != kb:
        issues.append({"category": "kind_mismatch", "sympy": ka, "sympy_bela": kb})
        return b
    if ka in ("class", "function"):
        compare_callable(ka, a, b, issues)
    if ka == "class":
        compare_class(a, b, issues)
    return b


def probe_module(name: str, identity: dict) -> dict:
    rec = {"module": name, "bela_module": rules.bela_path(name)}
    mod, err, deprecated = import_module(name)
    rec["deprecated"] = deprecated
    if mod is None:
        rec.update(status="sympy_import_error", error=err, names=[])
        return rec
    smod, sstatus, serr = bela_import(rec["bela_module"])
    rec["status"] = {
        "ok": "ok",
        "missing": "bela_missing",
        "error": "bela_import_error",
    }[sstatus]
    if serr:
        rec["error"] = serr
    rec["names_rule"], names = public_names(mod)
    entries, absent = [], []
    for n in names:
        try:
            a = getattr(mod, n)
        except Exception:  # noqa: BLE001 - __all__ lists a name it lacks
            absent.append(n)
            continue
        issues: list = []
        b = compare_name(n, a, smod, sstatus, issues)
        entry = {"name": n, "kind": rules.kind_of(a), "issues": issues}
        if rules.home(a):
            entry["home"] = rules.home(a)
        entries.append(entry)
        if rules.identity_matters(a):
            slot = identity.setdefault(id(a), [a, []])
            slot[1].append((f"{name}.{n}", None if b is None else id(b), b))
    rec["names"] = entries
    if smod is not None:
        rec["extra_names"] = extra_entries(mod, smod)
    if absent:
        rec["absent_in_sympy"] = absent  # listed in __all__, not importable
    return rec


def identity_record(identity: dict) -> dict:
    splits = []
    for _obj, locs in identity.values():
        parts = rules.partition_identity([(loc, oid) for loc, oid, _b in locs])
        if parts:
            splits.append(parts)
    return {"identity_splits": sorted(splits)}


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--module")
    p.add_argument("--skip", nargs="*", default=[])
    args = p.parse_args()
    with contextlib.redirect_stdout(sys.stderr):
        mods = discover(args.module)
    import sympy
    import sympy_bela

    emit(
        {"versions": {"sympy": sympy.__version__, "sympy_bela": sympy_bela.__version__}}
    )
    identity: dict = {}
    skip = set(args.skip)
    for m in mods:
        if m in skip:
            continue
        emit({"begin": m})
        with contextlib.redirect_stdout(sys.stderr):
            rec = probe_module(m, identity)
        emit({"record": rec})
    emit(identity_record(identity))


if __name__ == "__main__":
    main()
