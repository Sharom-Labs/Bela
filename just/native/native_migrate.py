# /// script
# requires-python = ">=3.12"
# ///
"""Migration helper for the shared native API (``crates/bela-native``).

For each SymPy operation named on the command line, print what migrating
it needs, derived mechanically:

- the ``Op`` descriptor skeleton from SymPy 1.14's ``inspect.signature``
  (name, SymPy home, parameter kinds and literal defaults; the ``Ty`` of
  each parameter guessed from its name and default, to review);
- the line for the table (``ops/mod.rs``) and the Python wiring (the
  module that must expose the builtin, ``add_functions`` or
  ``_native_install``);
- where bela implements it today: the Python object at SymPy's path
  (file and line of a Python shell, or the builtin's module), the Rust
  ``#[pyfunction]`` of that name in ``crates/bela-py``, and whether
  ``just gen-signatures`` carries an entry for it (to delete);
- verifier cases harvested from SymPy's own docstring examples (calls of
  the operation), in the case format of ``just/capi/gen_capi_native_tests.py``.

``--write-cases`` appends the harvested cases (those on which live SymPy
and bela's Python API already agree, unless ``--keep-mismatches``) to
the owning subsystem under ``tests/corpora/native_cases/``, loaded by
``just/native/_native_cases.py`` for the C test generator; then
``uv run just/capi/gen_capi_native_tests.py --verify <ops>`` checks the Python
API against live SymPy, and ``just test-c`` the C adapter.

Names: ``sympy.polys.polytools.div``, a top-level name (``div``), or a
method as ``Class.method`` (``Poly.div``). ``--missing GROUP`` takes the
remaining operations of a module from ``just native-coverage --json``.

Runs under the project's ``.venv`` (SymPy and the built bela),
re-executing itself there if needed.

Usage: uv run just/native/native_migrate.py [--write-cases] NAME...
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import ast
import doctest
import importlib
import inspect
import json
import os
import re
import subprocess
import time

from _native_cases_data import CASE_DIR as CASES_DIR

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
SIG_TABLE = ROOT / "crates" / "bela-py" / "src" / "core" / "signature" / "table.rs"
PY_SRC = ROOT / "crates" / "bela-py" / "src"
DOMAINS = {"ZZ", "QQ", "RR", "CC", "EX", "ZZ_I", "QQ_I"}

# Parameter names whose values SymPy sympifies (expression parameters).
EXPR_NAMES = {
    "f",
    "g",
    "h",
    "p",
    "q",
    "e",
    "expr",
    "a",
    "b",
    "x",
    "z",
    "z0",
    "x0",
    "seq",
    "eq",
    "rv",
    "self",
}
INT_NAMES = {"n", "m", "k", "prec", "maxsteps", "steps"}


def resolve(name: str):
    """(sympy object, qualified name, owner class or None)."""
    import sympy

    if name.startswith("sympy."):
        parts = name.split(".")
        for cut in range(len(parts) - 1, 0, -1):
            try:
                obj = importlib.import_module(".".join(parts[:cut]))
            except ImportError:
                continue
            owner = None
            for p in parts[cut:]:
                owner = obj
                obj = (
                    inspect.getattr_static(obj, p)
                    if isinstance(obj, type)
                    else getattr(obj, p)
                )
            if isinstance(obj, (staticmethod, classmethod)):
                obj = obj.__func__
            return obj, name, owner if isinstance(owner, type) else None
        raise SystemExit(f"cannot resolve {name}")
    if "." in name:
        cls_name, meth = name.split(".", 1)
        cls = getattr(sympy, cls_name)
        if not isinstance(cls, type) and isinstance(cls, sympy.Basic):
            # Public singleton names (EmptySet, Integers, ...) are instances;
            # descriptors and signatures belong to their actual class.
            cls = type(cls)
        fn = inspect.getattr_static(cls, meth)
        fn = fn.__func__ if isinstance(fn, (staticmethod, classmethod)) else fn
        home = f"{fn.__module__}.{fn.__qualname__}"
        return fn, home, cls
    obj = getattr(sympy, name)
    return obj, f"{obj.__module__}.{obj.__qualname__}", None


def rust_lit(v) -> str | None:
    if v is None:
        return "Lit::None"
    if isinstance(v, bool):
        return f"Lit::Bool({str(v).lower()})"
    if isinstance(v, int):
        return f"Lit::Int({v})"
    if isinstance(v, float):
        return f"Lit::Float({v!r})"
    if isinstance(v, str):
        return f'Lit::Str("{v}")'
    return None


def guess_ty(p: inspect.Parameter) -> str:
    d = p.default
    if p.kind == p.VAR_POSITIONAL:
        return "Ty::Expr"
    if isinstance(d, bool):
        return "Ty::Truthy"
    if isinstance(d, str):
        return "Ty::Any"
    if isinstance(d, int) or p.name in INT_NAMES:
        return "Ty::Int" if p.name in INT_NAMES else "Ty::Any"
    if p.name in EXPR_NAMES and d is inspect.Parameter.empty:
        return "Ty::Expr"
    return "Ty::Any"


def descriptor(obj, home: str, owner) -> tuple[str, str, list[str]]:
    """(Rust descriptor, OPS line, review notes)."""
    sig = inspect.signature(obj)
    notes = []
    short = home.rsplit(".", 1)[-1]
    rname = short.upper()
    params = []
    for p in sig.parameters.values():
        if p.kind == p.VAR_POSITIONAL:
            params.append(f'varargs("{p.name}", Ty::Expr)')
            continue
        if p.kind == p.VAR_KEYWORD:
            params.append(f'varkw("{p.name}")')
            continue
        ty = guess_ty(p)
        if p.default is inspect.Parameter.empty:
            if p.kind == p.KEYWORD_ONLY:
                notes.append(
                    f"{p.name}: required keyword-only (add a kwonly constructor without default)"
                )
            params.append(f'pos("{p.name}", {ty})')
            continue
        lit = rust_lit(p.default)
        if lit is None:
            lit = f'Lit::Name("{getattr(p.default, "__name__", repr(p.default))}")'
            notes.append(
                f"{p.name}: object default {p.default!r} (a named native default)"
            )
        ctor = "kwonly" if p.kind == p.KEYWORD_ONLY else "opt"
        params.append(f'{ctor}("{p.name}", {ty}, {lit})')
    plist = ",\n        ".join(params)
    if owner is not None:
        cls = owner.__name__
        rname = f"{cls.upper()}_{rname}"
        text = (
            f"pub static {rname}: Op = Op::method(\n"
            f'    "{cls}.{short}",\n    "{home}",\n    "{cls}",\n'
            f"    &[\n        {plist},\n    ],\n    Ty::Any,\n    {short},\n);"
        )
    else:
        text = (
            f"pub static {rname}: Op = Op::function(\n"
            f'    "{short}",\n    "{home}",\n'
            f"    &[\n        {plist},\n    ],\n    Ty::Any,\n    {short},\n);"
        )
    return text, f"    &<area>::{rname},", notes


def bela_now(home: str, owner) -> list[str]:
    """Where bela implements the operation today."""
    sys.path.insert(0, str(ROOT / "just"))
    from just.coverage import _api_surface_rules as rules

    out = []
    parts = home.split(".")
    obj = None
    for cut in range(len(parts) - 1, 0, -1):
        try:
            mod = importlib.import_module(rules.bela_path(".".join(parts[:cut])))
        except Exception:  # noqa: BLE001,S112 - not a module at this cut
            continue
        obj = mod
        for p in parts[cut:]:
            obj = (
                inspect.getattr_static(obj, p, None)
                if isinstance(obj, type)
                else getattr(obj, p, None)
            )
        break
    if obj is None:
        out.append("bela: not present at SymPy's path")
    elif type(obj).__name__ in ("builtin_function_or_method", "native_method"):
        mod = getattr(obj, "__module__", None) or getattr(
            getattr(obj, "__self__", None), "__name__", "?"
        )
        out.append(f"bela: builtin of module {mod}")
        if type(obj).__name__ == "native_method" or (
            hasattr(obj, "__self__")
            and type(obj.__self__).__name__ == "module"
            and obj.__name__ in {o[0] for o in __import__("sympy_bela")._sympy_bela._native_ops()}
        ):
            out.append("bela: ALREADY a shared-table operation")
    else:
        fn = getattr(obj, "__func__", obj)
        try:
            src = inspect.getsourcefile(fn)
            line = inspect.getsourcelines(fn)[1]
            out.append(
                f"bela: Python {Path(src).relative_to(ROOT)}:{line} (shell to delete)"
            )
        except (TypeError, OSError, ValueError):
            out.append(f"bela: {type(obj).__name__} {obj!r}")
    short = parts[-1]
    pat = re.compile(
        rf"^\s*(pub(\(crate\))?\s+)?fn {re.escape(short)}\s*[<(]", re.MULTILINE
    )
    for f in sorted(PY_SRC.rglob("*.rs")):
        text = f.read_text(encoding="utf-8")
        for m in pat.finditer(text):
            before = text[max(0, m.start() - 400) : m.start()]
            if (
                "#[pyfunction]" in before.split("\n\n")[-1]
                or "#[pyo3(" in before.split("\n\n")[-1]
            ):
                ln = text.count("\n", 0, m.start()) + 1
                out.append(
                    f"binding: {f.relative_to(ROOT)}:{ln} #[pyfunction] {short} (delete)"
                )
    if SIG_TABLE.exists() and f'.{short}"' in SIG_TABLE.read_text(encoding="utf-8"):
        out.append(
            f"gen-signatures: table.rs mentions {short} (check for an entry to drop)"
        )
    return out


class Skip(Exception):
    """A docstring call argument that has no case form."""


def arg_value(node: ast.AST):
    """A case argument from a doctest call's AST, or raise ValueError."""
    if isinstance(node, ast.Constant) and isinstance(
        node.value, (bool, int, type(None))
    ):
        return node.value
    if isinstance(node, ast.Constant) and isinstance(node.value, str):
        return ("T", node.value)
    if isinstance(node, ast.Name) and node.id in DOMAINS:
        return ("T", node.id)
    if isinstance(node, (ast.List, ast.Tuple, ast.Set, ast.Dict)):
        raise Skip(ast.unparse(node))
    src = ast.unparse(node)
    if re.search(r"\b(Poly|PurePoly|Matrix|lambda|ZZ|QQ)\b", src) or "=" in src:
        raise Skip(src)
    return ("E", src)


def harvest(obj, home: str, owner) -> list[tuple]:
    """Calls of the operation in SymPy's docstring examples."""
    doc = inspect.getdoc(obj) or ""
    short = home.rsplit(".", 1)[-1]
    name = f"{owner.__name__}.{short}" if owner is not None else short
    cases = []
    for ex in doctest.DocTestParser().get_examples(doc):
        try:
            tree = ast.parse(ex.source.strip(), mode="eval")
        except SyntaxError:
            continue
        call = tree.body
        if not isinstance(call, ast.Call):
            continue
        f = call.func
        is_fn = owner is None and isinstance(f, ast.Name) and f.id == short
        is_meth = owner is not None and isinstance(f, ast.Attribute) and f.attr == short
        if not (is_fn or is_meth) or any(isinstance(a, ast.Starred) for a in call.args):
            continue
        try:
            args = [arg_value(a) for a in call.args]
            if is_meth:
                args.insert(0, arg_value(f.value))
            kwargs = {k.arg: arg_value(k.value) for k in call.keywords if k.arg}
        except Skip:
            continue
        case = (name, args, kwargs)
        if case not in cases:
            cases.append(case)
    return cases


def case_src(case) -> str:
    def v(a):
        if isinstance(a, tuple):
            return f"{a[0]}({a[1]!r})"
        return repr(a)

    name, args, kwargs = case
    a = ", ".join(v(x) for x in args)
    k = ", ".join(f"{key!r}: {v(x)}" for key, x in kwargs.items())
    return f"    ({name!r}, [{a}], {{{k}}}),"


def append_cases(cases, homes: dict[str, str], directory: Path = CASES_DIR) -> None:
    """Append harvested cases to their owning subsystem, including loop-based lists."""
    from just.native._native_case_layout import case_path, group_for_module
    from just.native._native_case_paths import physical_group
    from just.native._native_cases import OP_GROUPS

    groups: dict[str, list] = {}
    for case in cases:
        # prep-N11: physical relocation must not split an existing op's cases.
        group = OP_GROUPS.get(case[0]) or group_for_module(homes[case[0]])
        groups.setdefault(group, []).append(case)
    for group, entries in groups.items():
        path = directory / f"{physical_group(case_path(group))}.py"
        existing = path.read_text(encoding="utf-8") if path.exists() else ""
        lines = list(
            dict.fromkeys(case_src(c) for c in entries if case_src(c) not in existing)
        )
        if not lines:
            continue
        if not existing:
            existing = (
                f'"""Reviewed shared-API cases: {group}."""\n\n'
                "from _native_case_types import E, M, T  # noqa: F401\n\nCASES = []\n"
            )
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(
            existing.rstrip() + "\n\nCASES.extend([\n" + "\n".join(lines) + "\n])\n",
            encoding="utf-8",
        )
        print(f"appended {len(lines)} cases to {path}")


def agree(case) -> tuple[bool, str]:
    sys.path.insert(0, str(ROOT / "just"))
    import sympy
    import sympy_bela.sympy as sympy_bela

    import just.capi.gen_capi_native_tests as gen

    name, args, kwargs = case
    conv = lambda a: (
        (gen.E if a[0] == "E" else gen.T)(a[1]) if isinstance(a, tuple) else a
    )
    args = [conv(a) for a in args]
    kwargs = {k: conv(x) for k, x in kwargs.items()}
    want = gen.call(sympy, name, args, kwargs)
    got = gen.call(sympy_bela, name, args, kwargs)
    return got == want, f"sympy {want!r} / sympy_bela {got!r}"


def missing(group: str) -> list[str]:
    out = ROOT / "target" / "native_coverage.json"
    subprocess.run(
        [
            "uv",
            "run",
            "just/native/native_coverage.py",
            "--no-build",
            "--json",
            str(out),
        ],
        cwd=ROOT,
        check=False,
        stdout=subprocess.DEVNULL,
    )
    data = json.loads(out.read_text(encoding="utf-8"))
    return sorted(
        k for k, t in data["targets"].items() if t["group"] == group and not t["op"]
    )


def main() -> None:
    try:
        import sympy  # noqa: F401
        import sympy_bela.sympy as sympy_bela  # noqa: F401
    except ImportError:
        if not PY.exists():
            sys.exit(f"{PY} not found: run `just setup` first")
        if os.environ.get("BELA_NATIVE_MIGRATE_REEXEC"):
            raise
        env = dict(os.environ, BELA_NATIVE_MIGRATE_REEXEC="1")
        sys.exit(subprocess.call([str(PY), __file__, *sys.argv[1:]], env=env))
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("names", nargs="*")
    p.add_argument(
        "--missing", metavar="GROUP", help="the remaining operations of a module"
    )
    p.add_argument(
        "--write-cases",
        action="store_true",
        help=f"append agreeing cases under {CASES_DIR.name}, grouped by API ownership",
    )
    p.add_argument(
        "--keep-mismatches", action="store_true", help="also write disagreeing cases"
    )
    p.add_argument("--brief", action="store_true", help="descriptors and cases only")
    args = p.parse_args()
    names = list(args.names)
    if args.missing:
        names += missing(args.missing)
    new_cases = []
    case_homes = {}
    t0 = time.perf_counter()
    for name in names:
        try:
            obj, home, owner = resolve(name)
        except (AttributeError, SystemExit) as e:
            print(f"## {name}: {e}\n")
            continue
        try:
            text, line, notes = descriptor(obj, home, owner)
        except (TypeError, ValueError) as e:
            print(f"## {home}: no signature ({e})\n")
            continue
        print(f"## {home}\n")
        print(text)
        print(line)
        for n in notes:
            print(f"// review: {n}")
        if not args.brief:
            for s in bela_now(home, owner):
                print(f"// {s}")
            if owner is None:
                print(
                    f'// python: add_functions(m, &["{home.rsplit(".", 1)[-1]}"]) in the module bela exposes it from'
                )
            else:
                print(
                    f'// python: _native_install({owner.__name__}, "{owner.__name__}") (once per class)'
                )
        cases = harvest(obj, home, owner)
        print(f"// {len(cases)} docstring cases:")
        for c in cases:
            ok, detail = agree(c)
            mark = "" if ok else f"  # MISMATCH {detail}"
            print(case_src(c) + mark)
            if ok or args.keep_mismatches:
                new_cases.append(c)
                case_homes[c[0]] = home
        print()
    if args.write_cases and new_cases:
        append_cases(new_cases, case_homes)

    print(f"// {len(names)} operations in {time.perf_counter() - t0:.1f}s")


if __name__ == "__main__":
    main()
