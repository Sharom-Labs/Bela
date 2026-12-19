# /// script
# requires-python = ">=3.12"
# ///
"""Scaffold shared-table operations (``crates/bela-native``) from a spec.

Given SymPy operations (functions or methods), writes everything a
migration needs except the kernels and the reviewed cases:

- ``crates/<crate>/src/ops/[AREA/]MODULE.rs``: one ``Op`` descriptor
  per operation with SymPy 1.14's exact signature (names, order, kinds,
  literal defaults; receiver class, ``classmethod``/``staticmethod``), a
  kernel stub per operation that binds the arguments by index and raises
  ``NotImplementedError`` until written, and the module's
  ``crate::register_ops!`` list. Registration is additive (collected by
  ``crates/bela-native/build.rs``), so ``ops/mod.rs``'s shared list is
  never edited; top-level modules are discovered from files. After the
  crate split the module goes to the operation crate owning its SymPy
  module (``crates/bela-native/op_crates.toml``), or to the crate already
  holding the module. ``--crate`` selects a reviewed implementation-owner
  exception (for example CSE/codegen). ``--area`` is a relative namespace,
  not an override to keep creating ops in base pending a move. Re-running
  on an existing module appends the new operations and extends its list.
- the Python wiring: a function becomes the table's builtin at SymPy's
  path (``_native_function`` lines appended to the mirroring
  ``python/sympy_bela`` module); a method's class gets
  ``_native_install(Cls, "Cls")`` if it has none yet (otherwise
  ``methods_of`` picks the new methods up by itself);
- ``tests/corpora/native_cases/<group>/MODULE.py``: the cases harvested from
  SymPy's docstrings (calls of the operation), plus a TODO line for each
  operation without one. The C header is generated from it as usual by
  ``uv run just/capi/gen_capi_native_tests.py``.

No test file is written: ``tests/py/native/test_op_table.py`` checks every
table operation's public object and signature. Behaviour tests (results,
errors) go by hand in ``tests/py/<owning package>/test_native_MODULE.py``.

It then prints what is left by hand: the kernels, the cases to review,
old shells and ``#[pyfunction]``s to delete (from ``just/native/native_migrate.py``),
and the commands to verify. Without ``--write`` it only prints the plan.

For the schema contribution workflow, use ``just new-op --schema --help``.

Operations come from the command line, a TOML spec, or the coverage
report (only operations not yet covered):

    uv run just/native/new_op.py --module ntheory_misc8 sympy.ntheory.factor_.smoothness
    uv run just/native/new_op.py --module holonomic8 --class sympy.holonomic.holonomic.HolonomicFunction
    uv run just/native/new_op.py --module unify8 --missing unify --match '*.core.*' --limit 10
    uv run just/native/new_op.py --spec ops.toml --write

When migrating an already-covered class away from old storage, use
``--class QUALIFIED --source-only`` to scaffold all methods the class defines
(including aliases, excluding inherited methods and properties). This mode
uses live SymPy only, so an editable extension need not load yet. It skips the
coverage filter and the current-bela implementation report; it never waives
live Python/C verification or certifies any operation as covered.

A spec file::

    module = "ntheory_misc8"   # ops/[area/]module.rs, case and test file stem
    area = ""                  # existing namespace in the chosen crate
    crate = "bela-native-ntheory"  # optional implementation-owner override
    group = "ntheory"          # optional; default: SymPy's top-level module
    [[op]]
    sympy = "sympy.ntheory.factor_.smoothness"
    types = { n = "Int" }      # optional Ty overrides by parameter name
    flags = ["detached"]       # optional Op builder calls

Runs under the project's ``.venv`` (SymPy and the built bela), re-executing
itself there if needed.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import fnmatch
import importlib
import inspect
import json
import os
import re
import subprocess
import tomllib
from dataclasses import dataclass, field

from _native_cases_data import CASE_DIR as CASES_DIR

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
sys.path.insert(0, str(ROOT / "just"))
from just.native import _native_layout

TESTS_DIR = ROOT / "tests" / "py"
PY_PKG = ROOT / "python"
FLAGS = {
    "detached",
    "identity_on_basic",
    "cacheit",
    "borrow_objects",
    "default_object",
    "object_slot",
}
TYS = {"Expr", "Basic", "Any", "Truthy", "Int", "Str", "Callable", "Matrix"}


@dataclass
class OpSpec:
    sympy: str
    types: dict[str, str] = field(default_factory=dict)
    flags: list[str] = field(default_factory=list)
    # Filled by resolve_op.
    name: str = ""
    static: str = ""
    owner: type | None = None
    obj: object = None
    home_module: str = ""
    method_kind: str = ""  # "", "classmethod", "staticmethod"


# --------------------------------------------------------------------------
# Resolution


def resolve_op(spec: OpSpec, migrate) -> OpSpec:
    obj, home, owner = migrate.resolve(spec.sympy)
    spec.obj, spec.owner = obj, owner
    spec.sympy = home
    short = home.rsplit(".", 1)[-1]
    if owner is not None:
        raw = inspect.getattr_static(owner, short)
        if isinstance(raw, classmethod):
            spec.method_kind = "classmethod"
        elif isinstance(raw, staticmethod):
            spec.method_kind = "staticmethod"
        spec.name = f"{owner.__name__}.{short}"
        spec.home_module = owner.__module__
        # Dunders and ordinary methods must remain distinct (__next__/next,
        # __copy__/copy, ...); rust_ident collapses their underscores.
        suffix = (
            f"dunder_{short.strip('_')}"
            if short.startswith("__") and short.endswith("__")
            else short
        )
        spec.static = rust_ident(f"{owner.__name__}_{suffix}").upper()
    else:
        spec.name = short
        spec.home_module = home.rsplit(".", 1)[0]
        spec.static = rust_ident(short).upper()
    return spec


def rust_ident(text: str) -> str:
    text = re.sub(r"\W", "_", text.strip("_")) or "op"
    text = re.sub(r"_+", "_", text)
    return text if not text[0].isdigit() else f"op_{text}"


def missing_targets(group: str) -> list[str]:
    out = ROOT / "target" / "native_coverage.json"
    out.parent.mkdir(exist_ok=True)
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
        check=True,
        stdout=subprocess.DEVNULL,
    )
    data = json.loads(out.read_text(encoding="utf-8"))
    return sorted(
        k for k, t in data["targets"].items() if t["group"] == group and not t["op"]
    )


# --------------------------------------------------------------------------
# Rust


def rust_lit(v) -> str | None:
    if v is None:
        return "Lit::None"
    if isinstance(v, bool):
        return f"Lit::Bool({str(v).lower()})"
    if isinstance(v, int) and -(2**63) <= v < 2**63:
        return f"Lit::Int({v})"
    if isinstance(v, float):
        return f"Lit::Float({v!r})"
    if isinstance(v, str):
        return "Lit::Str(" + json.dumps(v) + ")"
    for empty, lit in (((), "EmptyTuple"), ([], "EmptyList"), ({}, "EmptyDict")):
        if type(v) is type(empty) and v == empty:
            return f"Lit::{lit}"
    return None


def params_of(spec: OpSpec, migrate) -> tuple[list[str], list[str], list[str]]:
    """(Param constructors, parameter names, review notes)."""
    sig = inspect.signature(spec.obj)
    out, names, notes = [], [], []
    for p in sig.parameters.values():
        names.append(p.name)
        ty = spec.types.get(p.name)
        if ty is not None:
            if ty not in TYS:
                raise SystemExit(f"{spec.sympy}: unknown Ty {ty!r} for {p.name}")
            ty = f"Ty::{ty}"
        if p.kind == p.VAR_POSITIONAL:
            out.append(f'varargs("{p.name}", {ty or "Ty::Expr"})')
            continue
        if p.kind == p.VAR_KEYWORD:
            out.append(f'varkw("{p.name}")')
            continue
        ty = ty or migrate.guess_ty(p)
        if spec.owner is not None and not spec.method_kind and p.name == "self":
            ty = spec.types.get("self") and f"Ty::{spec.types['self']}" or "Ty::Any"
        if p.default is inspect.Parameter.empty:
            if p.kind == p.KEYWORD_ONLY:
                out.append(
                    f'Param {{ name: "{p.name}", kind: Kind::KeywordOnly, '
                    f"ty: {ty}, default: None }}"
                )
            elif p.kind == p.POSITIONAL_ONLY:
                out.append(f'posonly("{p.name}", {ty})')
            else:
                out.append(f'pos("{p.name}", {ty})')
            continue
        lit = rust_lit(p.default)
        if lit is None:
            lit = f'Lit::Name("{getattr(p.default, "__name__", repr(p.default))}")'
            notes.append(f"{p.name}: object default {p.default!r}; check Lit::Name")
        ctor = "kwonly" if p.kind == p.KEYWORD_ONLY else "opt"
        out.append(f'{ctor}("{p.name}", {ty}, {lit})')
    return out, names, notes


def descriptor_src(spec: OpSpec, migrate) -> tuple[str, list[str]]:
    params, names, notes = params_of(spec, migrate)
    kernel = spec.static.lower()
    plist = "".join(f"        {p},\n" for p in params)
    if spec.owner is None:
        head = (
            f"pub static {spec.static}: Op = Op::function(\n"
            f'    "{spec.name}",\n    "{spec.sympy}",\n'
        )
    else:
        head = (
            f"pub static {spec.static}: Op = Op::method(\n"
            f'    "{spec.name}",\n    "{spec.sympy}",\n    "{spec.owner.__name__}",\n'
        )
    builders = [f".{spec.method_kind}()"] if spec.method_kind else []
    for flag in spec.flags:
        if flag not in FLAGS:
            raise SystemExit(f"{spec.sympy}: unknown flag {flag!r} ({sorted(FLAGS)})")
        builders.append(f".{flag}()")
    tail = "".join(builders)
    binds = "".join(
        f"    let _{rust_ident(n)} = a.given({i}); // {n}\n"
        for i, n in enumerate(names)
    )
    try:
        sig = f"{spec.sympy.rsplit('.', 1)[-1]}{inspect.signature(spec.obj)}"
    except (TypeError, ValueError):
        sig = spec.sympy
    text = (
        f"/// `{sig}`\n"
        + head
        + f"    &[\n{plist}    ],\n    Ty::Any,\n    {kernel},\n){tail};\n\n"
        f"fn {kernel}(c: &Ctx<'_>, a: &Args) -> Result<Value> {{\n"
        f"    let _ = c;\n{binds}"
        f"    // TODO(new-op): kernel for {spec.sympy}.\n"
        f'    Err(Error::NotImplemented("{spec.name}: kernel not written".into()).into())\n'
        f"}}\n"
    )
    return text, notes


MODULE_HEADER = """//! {doc}
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{{OP_IMPORTS}};
use crate::value::Value;
use bela_core::Error;

"""

REGISTER_RE = re.compile(r"^crate::register_ops!\s*\{(?P<body>[^}]*)\}", re.MULTILINE)


def write_module(path: Path, specs, migrate, doc: str, notes: dict) -> list[OpSpec]:
    existing = path.read_text(encoding="utf-8") if path.exists() else ""
    added = []
    chunks = []
    for s in specs:
        # Existing modules may use older identifiers. Match the descriptor's
        # qualified operation name too, so re-scaffolding is still idempotent.
        registered = re.search(
            rf'Op::(?:method|function)\(\s*"[^"\n]+",\s*"{re.escape(s.sympy)}"',
            existing,
        )
        if registered:
            print(f"  {s.static}: already in {path.relative_to(ROOT)}, skipped")
            continue
        while re.search(rf"pub static {s.static}\b", existing) or any(
            previous.static == s.static for previous in added
        ):
            s.static += "_METHOD"
        text, n = descriptor_src(s, migrate)
        notes[s.sympy] = n
        chunks.append(text)
        added.append(s)
    if not added:
        return []
    if not existing:
        existing = MODULE_HEADER.format(doc=doc)
    body = existing.rstrip("\n") + "\n\n" + "\n".join(chunks)
    m = REGISTER_RE.search(body)
    names = [x.strip() for x in m.group("body").split(",") if x.strip()] if m else []
    names += [s.static for s in added]
    block = "crate::register_ops! {\n" + "".join(f"    {n},\n" for n in names) + "}\n"
    body = (
        REGISTER_RE.sub(lambda _m: block.rstrip("\n"), body)
        if m
        else body.rstrip("\n") + "\n\n" + block
    )
    # Import exactly the `crate::op` items the descriptors use.
    used = ["Op", "Ty"]
    used += [k for k in ("Kind", "Lit", "Param") if re.search(rf"\b{k}(::| \{{)", body)]
    used += [
        f
        for f in ("kwonly", "opt", "pos", "posonly", "varargs", "varkw")
        if re.search(rf"(?<![\w.]){f}\(\"", body)
    ]
    body = re.sub(
        r"^use crate::op::(\{[^}]*\}|OP_IMPORTS|\w+);$",
        "use crate::op::{" + ", ".join(used) + "};",
        body,
        count=1,
        flags=re.MULTILINE,
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(body.rstrip("\n") + "\n", encoding="utf-8")
    return added


def module_file(area: str, module: str, sympy: str, crate_name: str = "") -> Path:
    """An existing module stays put; a new one uses the reserved destination."""
    if area and (
        not Path(area).parts
        or Path(area).is_absolute()
        or not all(
            re.fullmatch(_native_layout.IDENT, part) for part in Path(area).parts
        )
    ):
        raise ValueError("--area must be a relative Rust namespace below src/ops")
    top = Path(area).parts[0] if area else module
    if not re.fullmatch(_native_layout.IDENT, module):
        raise ValueError(f"invalid Rust module name: {module}")
    if (
        top in _native_layout.RESERVED_MODULES
        or module in _native_layout.RESERVED_MODULES
    ):
        raise ValueError("module name is reserved for facade/discovery wiring")
    layout = _native_layout.load_layout(ROOT)
    owners = _native_layout.module_owners(layout, ROOT) if layout else {}
    if crate_name and layout:
        _native_layout.area_crate(layout, crate_name)
    matches = [
        candidate
        for ops in _native_layout.all_ops_dirs(ROOT)
        for candidate in (ops / area / f"{module}.rs", ops / area / module / "mod.rs")
        if candidate.is_file()
    ]
    if len(matches) > 1:
        raise ValueError(f"ambiguous existing module {module}: {matches}")
    if matches:
        if (
            crate_name
            and matches[0].relative_to(ROOT / "crates").parts[0] != crate_name
        ):
            raise ValueError(
                f"{module} already belongs to {matches[0]}; --crate never moves it"
            )
        return matches[0]
    ops = _native_layout.ops_dir_for(sympy, area, ROOT, crate_name)
    if top in owners and owners[top] != ops.relative_to(ROOT / "crates").parts[0]:
        raise ValueError(
            f"module name {top} is reserved by {owners[top]}; use a unique name"
        )
    return ops / area / f"{module}.rs"


def declare_module(rust: Path, area: str, module: str) -> str | None:
    """Root modules are discovered by build.rs; area-local lists stay lane-owned."""
    if not area:
        return None
    # Directory modules may use either foo/mod.rs or foo.rs. Re-scaffolding
    # foo/mod.rs itself must not insert `mod foo;` inside foo.
    if rust.name == "mod.rs":
        return None
    parent = rust.parent / "mod.rs"
    if not parent.is_file():
        parent = rust.parent.with_suffix(".rs")
    vis = "pub mod"
    text = parent.read_text(encoding="utf-8")
    if re.search(rf"^\s*(pub(\(crate\))?\s+)?mod {module};", text, re.MULTILINE):
        return None
    parent.write_text(text.rstrip("\n") + f"\n{vis} {module};\n", encoding="utf-8")
    return str(parent.relative_to(ROOT))


# --------------------------------------------------------------------------
# Python wiring


def python_module_file(module: str) -> Path | None:
    rel = Path(*module.split("."))
    for p in (PY_PKG / rel.with_suffix(".py"), PY_PKG / rel / "__init__.py"):
        if p.exists():
            return p
    return None


def wire_python(specs, write: bool) -> list[str]:
    actions = []
    edits: dict[Path, list[str]] = {}
    for s in specs:
        sym_mod = "sympy_bela" + s.home_module[len("sympy") :]
        if s.owner is None:
            f = python_module_file(sym_mod)
            short = s.name
            if f is None:
                actions.append(
                    f"{s.sympy}: no python/{sym_mod.replace('.', '/')}.py; add "
                    f'"{short}" to the add_functions list of its crates/bela-py module'
                )
                continue
            text = f.read_text(encoding="utf-8")
            if f'_native_function("{short}"' in text:
                continue
            line = f'{short} = _r._native_function("{short}", _sys.modules[__name__])'
            edits.setdefault(f, []).append(line)
        else:
            cls = s.owner.__name__
            pat = re.compile(rf"_native_install\(\s*\w+,\s*\"{re.escape(cls)}\"")
            hit = any(
                pat.search(p.read_text(encoding="utf-8"))
                for p in list(PY_PKG.rglob("*.py"))
            ) or any(
                f'"{cls}"' in p.read_text(encoding="utf-8")
                for p in (ROOT / "crates" / "bela-py" / "src").rglob("*.rs")
                if "native_install" in p.read_text(encoding="utf-8")
            )
            if hit:
                continue
            f = python_module_file(sym_mod)
            line = f'_r._native_install({cls}, "{cls}")'
            if f is None or not re.search(
                rf"^class {cls}\b", f.read_text("utf-8"), re.MULTILINE
            ):
                actions.append(
                    f"{s.sympy}: class {cls} is not a Python class in "
                    f"{sym_mod}; install its native methods where it is defined "
                    f'(_native_install(cls, "{cls}"))'
                )
                continue
            if line not in f.read_text(encoding="utf-8") and line not in edits.get(
                f, []
            ):
                edits.setdefault(f, []).append(line)
    for f, lines in edits.items():
        rel = f.relative_to(ROOT)
        actions.append(f"{rel}: +{len(lines)} wiring line(s)")
        if not write:
            continue
        text = f.read_text(encoding="utf-8").rstrip("\n")
        imports = []
        if re.search(r"^import sys$", text, re.MULTILINE):
            lines = [x.replace("_sys.modules", "sys.modules") for x in lines]
        elif not re.search(r"^import sys as _sys$", text, re.MULTILINE):
            imports.append("import sys as _sys")
        if not re.search(
            r"^(from sympy_bela import _sympy_bela as _r|import sympy_bela\._sympy_bela as _r)$",
            text,
            re.MULTILINE,
        ):
            imports.append("from sympy_bela import _sympy_bela as _r")
        block = "\n\n# Shared-table operations (scaffolded by just/native/new_op.py).\n"
        block += "".join(f"{i}  # noqa: E402\n" for i in imports)
        block += "".join(f"{x}\n" for x in lines)
        f.write_text(text + "\n" + block, encoding="utf-8")
    return actions


# --------------------------------------------------------------------------
# Cases and tests


def case_file(group: str, module: str) -> Path:
    from just.native._native_case_layout import CASE_PATHS, case_path

    for logical in (module, f"{group}/{module}"):
        if logical in CASE_PATHS:
            return CASES_DIR / f"{case_path(logical)}.py"
    # prep-N8 / prep-N9: append to moved catalogs, never recreate flat shadows.
    from just.native._native_n8n9_cases import CATALOG_PATHS

    for physical in CATALOG_PATHS.values():
        if Path(physical).parts[-2] == module:
            return CASES_DIR / physical
    if group in {"printing", "codegen", "geometry", "vector", "utilities"}:
        return CASES_DIR / group / module / "cases.py"
    # prep-N5/N13: keep each operation concept in its mirrored directory.
    if group in {"physics", "integrals"}:
        return CASES_DIR / group / module / f"{module}.py"
    # prep-N4 / prep-N14: existing catalog modules retain their mirrored home.
    from just.native._native_n4n14_cases import CATALOG_PATHS

    if module in CATALOG_PATHS:
        return CASES_DIR / CATALOG_PATHS[module]
    if group in {"tensor", "functions", "simplify", "concrete"}:
        return CASES_DIR / group / module / "cases.py"
    # A legacy flat group (physics.py) shadows a same-named namespace
    # directory, so its new batches must remain flat siblings.
    if (CASES_DIR / f"{group}.py").exists():
        return CASES_DIR / f"{module}.py"
    return CASES_DIR / group / f"{module}.py"


def write_cases(path: Path, specs, migrate) -> tuple[int, list[str]]:
    existing = path.read_text(encoding="utf-8") if path.exists() else ""
    lines, without = [], []
    for s in specs:
        cases = migrate.harvest(s.obj, s.sympy, s.owner)
        fresh = [c for c in cases if migrate.case_src(c) not in existing]
        if not cases:
            without.append(s.name)
            lines.append(f"    # TODO(new-op): ({s.name!r}, [...], {{}}),")
        for c in fresh:
            lines.append(migrate.case_src(c))
    if not lines:
        return 0, without
    if not existing:
        existing = (
            f'"""Shared-API cases: {path.stem} (scaffolded by just/native/new_op.py;\n'
            'review, and add cases for real results and errors)."""\n\n'
            "from _native_case_types import E, M, T  # noqa: F401\n\nCASES = []\n"
        )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        existing.rstrip() + "\n\nCASES.extend([\n" + "\n".join(lines) + "\n])\n",
        encoding="utf-8",
    )
    return sum(not x.lstrip().startswith("#") for x in lines), without


def mirrored_test_path(group: str, module: str, specs) -> Path:
    """Follow source packages, including modules promoted to __init__.py."""
    owners = []
    for spec in specs:
        parts = spec.home_module.removeprefix("sympy.").split(".")
        if not parts or parts[0] != group:
            return TESTS_DIR / group / f"test_native_{module}.py"
        source = ROOT / "python" / "sympy_bela" / Path(*parts)
        if source.with_suffix(".py").is_file():
            parts = parts[:-1]
        elif not (source / "__init__.py").is_file():
            return TESTS_DIR / group / f"test_native_{module}.py"
        owners.append(parts)
    common = []
    for level in zip(*owners):
        if len(set(level)) != 1:
            break
        common.append(level[0])
    return TESTS_DIR.joinpath(*common) / f"test_native_{module}.py"


# --------------------------------------------------------------------------


def fmt(rust: Path, python: list[Path]) -> None:
    """Format what was written, as `just pre-merge` checks it."""
    subprocess.run(
        ["rustfmt", "--edition", "2024", "--config", "skip_children=true", str(rust)],
        check=False,
    )
    existing = [str(p) for p in python if p.exists()]
    if existing:
        subprocess.run(
            ["uv", "run", "--no-sync", "ruff", "format", "-q", *existing],
            cwd=ROOT,
            check=False,
        )
        subprocess.run(
            ["uv", "run", "--no-sync", "ruff", "check", "-q", "--fix", *existing],
            cwd=ROOT,
            check=False,
        )


def reexec(*, require_bela: bool) -> None:
    try:
        import sympy  # noqa: F401

        if require_bela:
            import sympy_bela  # noqa: F401
    except ImportError:
        if not PY.exists():
            sys.exit(f"{PY} not found: run `just setup` first")
        if os.environ.get("BELA_NEW_OP_REEXEC"):
            raise
        env = dict(os.environ, BELA_NEW_OP_REEXEC="1")
        sys.exit(subprocess.call([str(PY), __file__, *sys.argv[1:]], env=env))


def main() -> None:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("names", nargs="*", help="SymPy operations (qualified names)")
    p.add_argument("--spec", type=Path, help="TOML spec (see above)")
    p.add_argument("--module", help="ops module stem (e.g. ntheory_misc8)")
    p.add_argument(
        "--area", default="", help="existing namespace under the destination's ops/"
    )
    p.add_argument(
        "--crate",
        dest="crate_name",
        help="implementation-owner area crate (never base)",
    )
    p.add_argument("--group", help="case and test directory (default: SymPy area)")
    p.add_argument("--class", dest="cls", help="all uncovered methods of a class")
    p.add_argument(
        "--source-only",
        action="store_true",
        help="with --class, scaffold all own methods from SymPy without probing bela; not verification",
    )
    p.add_argument("--missing", metavar="GROUP", help="uncovered operations of GROUP")
    p.add_argument("--match", help="fnmatch filter on qualified names")
    p.add_argument("--limit", type=int, help="take at most N operations")
    p.add_argument(
        "--type",
        action="append",
        default=[],
        metavar="PARAM=TY",
        help="Ty override for a parameter name, for every operation",
    )
    p.add_argument("--flag", action="append", default=[], help="Op builder for all")
    p.add_argument("--write", action="store_true", help="write files (else plan only)")
    p.add_argument(
        "--lane", help="operation reservation lane (else infer from worktree)"
    )
    args = p.parse_args()

    spec_data = tomllib.loads(args.spec.read_text("utf-8")) if args.spec else {}
    module = args.module or spec_data.get("module")
    area = args.area or spec_data.get("area", "")
    if not module:
        p.error("--module (or `module` in the spec) is required")
    module = rust_ident(module)
    if args.source_only and (not args.cls or args.missing):
        p.error("--source-only requires --class and cannot combine with --missing")

    reexec(require_bela=not args.source_only)
    sys.path.insert(0, str(ROOT / "just"))
    migrate = importlib.import_module("just.native.native_migrate")

    global_types = dict(x.split("=", 1) for x in args.type)
    specs = [
        OpSpec(
            o["sympy"],
            {**global_types, **o.get("types", {})},
            [*args.flag, *o.get("flags", [])],
        )
        for o in spec_data.get("op", [])
    ]
    names = list(args.names)
    if args.source_only:
        module_name, class_name = args.cls.rsplit(".", 1)
        owner = getattr(importlib.import_module(module_name), class_name)
        names += [
            f"{args.cls}.{name}"
            for name, member in vars(owner).items()
            if inspect.isfunction(member)
            or isinstance(member, (classmethod, staticmethod))
        ]
    elif args.missing or args.cls:
        group = args.missing or args.cls.removeprefix("sympy.").split(".")[0]
        pool = missing_targets(group)
        if args.cls:
            pool = [n for n in pool if n.startswith(args.cls + ".")]
        names += pool
    if args.match:
        names = [n for n in names if fnmatch.fnmatch(n, args.match)]
    if args.limit:
        names = names[: args.limit]
    specs += [OpSpec(n, dict(global_types), list(args.flag)) for n in names]
    resolved = []
    for s in specs:
        try:
            resolved.append(resolve_op(s, migrate))
            inspect.signature(s.obj)
        except (AttributeError, SystemExit, TypeError, ValueError) as e:
            print(f"skip {s.sympy}: {e}")
            if resolved and resolved[-1] is s:
                resolved.pop()
    if not resolved:
        sys.exit("no operations to scaffold")
    seen = {}
    for s in resolved:
        seen.setdefault(s.sympy, s)
    resolved = list(seen.values())

    group = args.group or spec_data.get("group") or resolved[0].sympy.split(".")[1]
    crate_name = args.crate_name or spec_data.get("crate", "")
    try:
        rust = module_file(area, module, resolved[0].sympy, crate_name)
        layout = _native_layout.load_layout(ROOT)
        if layout and not rust.exists() and not crate_name:
            owners = {_native_layout.route(s.sympy, layout).name for s in resolved}
            if len(owners) != 1:
                p.error(
                    f"mixed implementation owners {sorted(owners)}; split the spec or review --crate"
                )
    except ValueError as error:
        p.error(str(error))
    cases = case_file(group, module)
    test = mirrored_test_path(group, module, resolved)
    print(f"{len(resolved)} operation(s) -> {rust.relative_to(ROOT)}")
    for s in resolved:
        kind = f" ({s.method_kind})" if s.method_kind else ""
        print(f"  {s.static:<40} {s.sympy}{kind}")
    if not args.write:
        for s in resolved:
            print()
            print(descriptor_src(s, migrate)[0])
        print("\n(plan only; pass --write)")
        return

    # Reserve the entire batch atomically before writing any scaffold files.
    from just.native.claim_op import ClaimError, claim_paths, current_lane, lane_name

    try:
        lane = lane_name(args.lane) if args.lane else current_lane()
        for warning in claim_paths([s.sympy for s in resolved], lane):
            print(f"warning: {warning}", file=sys.stderr)
    except ClaimError as error:
        sys.exit(f"new-op: {error}")

    # Before any wiring changes the Python package (it imports sympy_bela).
    leftovers = []
    if args.source_only:
        print(
            "Source-only scaffolding: no coverage probe or bela implementation report; verify later."
        )
    else:
        leftovers = [
            f"{s.name}: {line}"
            for s in resolved
            for line in migrate.bela_now(s.sympy, s.owner)
            if "(delete)" in line
            or "shell to delete" in line
            or "gen-signatures" in line
        ]
    notes: dict[str, list[str]] = {}
    doc = f"Shared-table operations of `{resolved[0].home_module}` and related."
    added = write_module(rust, resolved, migrate, doc, notes)
    parent = declare_module(rust, area, module)
    wiring = wire_python(added, write=True)
    n_cases, without = write_cases(cases, added, migrate)

    fmt(rust, [cases, *(ROOT / w.split(":")[0] for w in wiring if ": +" in w)])
    print("\nwrote:")
    print(f"  {rust.relative_to(ROOT)} (+{len(added)} descriptors, kernel stubs)")
    if parent:
        print(f"  {parent}: mod {module}")
    for w in wiring:
        print(f"  {w}")
    print(f"  {cases.relative_to(ROOT)} (+{n_cases} docstring cases)")
    print("\nby hand:")
    print(f"  - kernels: grep -n 'TODO(new-op)' {rust.relative_to(ROOT)}")
    for home, ns in notes.items():
        for n in ns:
            print(f"  - review {home}: {n}")
    if without:
        print(f"  - cases (none in SymPy's docstrings): {', '.join(without)}")
    for line in leftovers:
        print(f"  - {line}")
    print(f"  - behaviour tests (results, errors): {test.relative_to(ROOT)}")
    ops = " ".join(f"'{s.name}'" for s in added)
    print("\nthen:")
    print("  just build-ext")
    print(f"  uv run just/capi/gen_capi_native_tests.py --verify {ops}")
    print("  uv run just/capi/gen_capi_native_tests.py")
    print(f"  just pre-merge {group}")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--schema"]:
        from just.native.new_schema_op import main as schema_main

        schema_main(sys.argv[2:])
    else:
        main()
