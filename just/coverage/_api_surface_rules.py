"""Pure comparison rules for just/coverage/api_surface.py (no SymPy/bela imports).

Everything here takes plain objects or source text and returns plain data,
so the rules are unit-testable without either library.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import ast
import functools
import inspect
import re
import types
from pathlib import PurePosixPath

# Path components that mark test/benchmark code, not public API.
SKIP_PARTS = frozenset({"tests", "benchmarks", "conftest"})
# Whole subtrees that are test harness rather than math API.
SKIP_PREFIXES = ("sympy.testing",)

# Issue categories. "Gap" categories make a name non-conforming;
# signature_unavailable only means the comparison could not be made.
GAP_CATEGORIES = (
    "missing_module",
    "bela_import_error",
    "missing_name",
    "kind_mismatch",
    "signature_mismatch",
    "init_signature_mismatch",
    "init_signature_hidden",
    "mro_mismatch",
    "missing_members",
    "identity_split",
    "sympy_object",
)
INFO_CATEGORIES = ("signature_unavailable",)
CATEGORIES = GAP_CATEGORIES + INFO_CATEGORIES
# Per-module gap for names bela has that SymPy's module doesn't (counted
# per module, apart from the per-SymPy-name categories above).
EXTRA_CATEGORY = "extra_name"
# bela's own modules (its API beyond SymPy's): never extra names.
BELA_ONLY_MODULES = frozenset(
    {"sympy_bela", "sympy_bela._engine", "sympy_bela._interop"}
)

# Functions with bela's own keyword-only option `bela=None`, an accepted
# addition to SymPy's signature (docs/differences-from-sympy.md): a call
# without it means the same as in SymPy.
WITH_BELA_OPTION = frozenset({"hessian"})
BELA_OPTION = ["bela", "KEYWORD_ONLY", "None"]

# Values whose identity is meaningless (interned/copied freely).
PRIMITIVES = (int, float, complex, str, bytes, bool, type(None), tuple, frozenset)


def module_name(rel: str, root: str = "sympy") -> str | None:
    """Dotted module for a .py path relative to the package dir, or None if
    the file is skipped: test/benchmark files, private (``_``-prefixed)
    components, non-identifier directories (data such as autolev's
    ``test-examples``), and the ``sympy.testing`` harness."""
    parts = list(PurePosixPath(rel).parts)
    if not parts or not parts[-1].endswith(".py"):
        return None
    stem = parts[-1][:-3]
    parts = parts[:-1] if stem == "__init__" else [*parts[:-1], stem]
    if any(p in SKIP_PARTS or p.startswith("_") or not p.isidentifier() for p in parts):
        return None
    name = ".".join([root, *parts])
    if any(name == p or name.startswith(p + ".") for p in SKIP_PREFIXES):
        return None
    return name


def bela_path(sympy_module: str) -> str:
    """The bela module that must mirror a SymPy module."""
    return "sympy_bela.sympy" + sympy_module[len("sympy") :]


def top_level(sympy_module: str) -> str:
    """Reporting group: ``sympy.core.add`` -> ``core``; ``sympy`` itself -> ``sympy``."""
    parts = sympy_module.split(".")
    return parts[1] if len(parts) > 1 else parts[0]


def _bound_names(node: ast.AST) -> list[str]:
    out = []
    for t in ast.walk(node):
        if isinstance(t, ast.Name) and isinstance(t.ctx, ast.Store):
            out.append(t.id)
    return out


def defined_names(source: str) -> list[str]:
    """Public names a module *defines* (not imports): top-level def/class and
    assignment targets, including inside top-level if/try/with blocks."""
    tree = ast.parse(source)
    names: list[str] = []

    def visit(body):
        for node in body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                names.append(node.name)
            elif isinstance(node, (ast.Assign, ast.AnnAssign, ast.AugAssign)):
                targets = (
                    node.targets if isinstance(node, ast.Assign) else [node.target]
                )
                for t in targets:
                    names.extend(_bound_names(t))
            elif isinstance(node, ast.If):
                visit(node.body)
                visit(node.orelse)
            elif isinstance(node, ast.Try):
                visit(node.body)
                visit(node.orelse)
                visit(node.finalbody)
                for h in node.handlers:
                    visit(h.body)
            elif isinstance(node, (ast.With, ast.For, ast.While)):
                visit(node.body)

    visit(tree.body)
    return sorted({n for n in names if not n.startswith("_")})


def dir_names(mod) -> set[str]:
    """A module's ``dir()`` (empty if its ``__dir__`` breaks)."""
    try:
        return set(dir(mod))
    except Exception:  # noqa: BLE001 - a broken module __dir__
        return set()


def extra_names(sympy_names, bela_names, sympy_all, bela_all, exempt=()):
    """Public names the bela module has that SymPy's same module doesn't, as
    sorted ``(name, in_all)`` pairs: public attributes absent from SymPy's
    module, plus ``__all__`` entries SymPy's ``__all__`` lacks (or, when
    SymPy's module has no ``__all__``, entries naming none of its
    attributes; ``in_all`` marks the ones a star import takes).
    ``*_names`` are the modules' ``dir()``; ``*_all`` may be None;
    ``exempt`` names (see ``exempt_attrs``) are never extra."""
    sympy_names = set(sympy_names)
    star = set(bela_all or ())
    extra = {n for n in bela_names if not n.startswith("_")} - sympy_names
    if sympy_all is not None:
        extra |= star - set(sympy_all)
    else:
        extra |= star - sympy_names
    extra -= set(exempt)
    return [(n, n in star) for n in sorted(extra)]


def exempt_attrs(mod, has_counterpart=lambda name: True) -> set[str]:
    """Public attributes of ``mod`` that are not extra API: its own
    submodules whose name ``has_counterpart`` accepts (one SymPy has too;
    importing it binds it on the package, as in SymPy) and ``__future__``
    features (``from __future__ import annotations``)."""
    import __future__

    base = getattr(mod, "__name__", "")
    out = set()
    for n in {n for n in dir_names(mod) if not n.startswith("_")}:
        v = getattr(mod, n, None)
        if (
            isinstance(v, __future__._Feature)
            or (isinstance(v, types.ModuleType) and v.__name__ in BELA_ONLY_MODULES)
            or (
                isinstance(v, types.ModuleType)
                and v.__name__.startswith(base + ".")
                and has_counterpart(n)
            )
        ):
            out.add(n)
    return out


def kind_of(obj) -> str:
    """Coarse kind: module, class, function, or instance:<TypeName>."""
    if isinstance(obj, types.ModuleType):
        return "module"
    if isinstance(obj, type):
        return "class"
    if inspect.isroutine(obj) or isinstance(obj, functools.partial):
        return "function"
    # The shared native API's functions with object defaults
    # (`simplify(..., measure=count_ops)`): callables with an exact
    # `__signature__`, as builtins are functions.
    if type(obj).__name__ == "native_function":
        return "function"
    return "instance:" + type(obj).__name__


def home(obj) -> str | None:
    """Where a class or function is defined (``module.qualname``)."""
    if kind_of(obj) not in ("class", "function"):
        return None
    mod, qual = getattr(obj, "__module__", None), getattr(obj, "__qualname__", None)
    return f"{mod}.{qual}" if isinstance(mod, str) and isinstance(qual, str) else None


def identity_matters(obj) -> bool:
    """Whether ``a is b`` is meaningful for this SymPy object: classes,
    functions, and instances of SymPy-defined types (singletons such as
    ``pi`` or ``S``). Modules are compared by path; plain values (ints,
    strings, typing aliases, dicts) are freely copied or interned."""
    kind = kind_of(obj)
    if kind in ("class", "function"):
        return True
    if kind == "module" or isinstance(obj, PRIMITIVES):
        return False
    mod = getattr(type(obj), "__module__", "") or ""
    return mod.split(".")[0] == "sympy"


_ADDR = re.compile(r" at 0x[0-9a-fA-F]+")
_LIB = re.compile(r"\bsympy_bela(\.sympy)?\b")


def _default_repr(value) -> str:
    try:
        text = repr(value)
    except Exception:  # noqa: BLE001 - foreign objects may fail to repr
        text = f"<{type(value).__name__}>"
    # A default that is a library object names its own package.
    return _LIB.sub("sympy", _ADDR.sub("", text))


def signature_of(obj):
    """Normalized signature: list of [name, kind, default-repr-or-None], or
    None if ``inspect.signature`` cannot produce one."""
    try:
        sig = inspect.signature(obj)
    except (TypeError, ValueError, RecursionError):
        return None
    out = []
    for p in sig.parameters.values():
        default = None if p.default is p.empty else _default_repr(p.default)
        out.append([p.name, p.kind.name, default])
    return out


def without_bela_option(name, sig):
    """The signature of the bela function `name` without an accepted
    `bela=None` (``WITH_BELA_OPTION``)."""
    if sig is None or name not in WITH_BELA_OPTION:
        return sig
    return [p for p in sig if p != BELA_OPTION]


def format_signature(sig) -> str:
    if sig is None:
        return "<unavailable>"
    parts = []
    prev = None
    for name, kind, default in sig:
        if kind == "KEYWORD_ONLY" and prev not in ("KEYWORD_ONLY", "VAR_POSITIONAL"):
            parts.append("*")
        if prev == "POSITIONAL_ONLY" and kind != "POSITIONAL_ONLY":
            parts.append("/")
        star = {"VAR_POSITIONAL": "*", "VAR_KEYWORD": "**"}.get(kind, "")
        parts.append(star + name + ("" if default is None else "=" + default))
        prev = kind
    if prev == "POSITIONAL_ONLY":
        parts.append("/")
    return "(" + ", ".join(parts) + ")"


# bela's native substrate (handle classes such as ``Base``): an
# implementation detail with no SymPy counterpart, left out of MRO names.
NATIVE_MODULES = frozenset({"sympy_bela._sympy_bela"})


def mro_names(cls, prefix: str) -> list[str]:
    """Class names in the MRO that matter for isinstance(): classes from the
    library (``prefix``) that are public, plus non-object builtins. bela's
    native substrate (NATIVE_MODULES) is left out."""
    out = []
    for c in getattr(cls, "__mro__", ()):
        mod = getattr(c, "__module__", "") or ""
        name = c.__name__
        if c is object or mod in NATIVE_MODULES:
            continue
        if mod == "builtins" or (
            mod.split(".")[0] in (prefix, "sympy") and not name.startswith("_")
        ):
            out.append(name)
    return out


def signature_diff(sa, sb) -> str:
    """What differs between two normalized signatures, coarsest first:
    ``arity`` (parameter count), ``kinds``, ``names``, else ``defaults``."""
    if len(sa) != len(sb):
        return "arity"
    if [p[1] for p in sa] != [p[1] for p in sb]:
        return "kinds"
    if [p[0] for p in sa] != [p[0] for p in sb]:
        return "names"
    return "defaults"


def compare_mro(sympy_mro: list[str], bela_mro: list[str]):
    """None if equal, else {missing, extra, order_only}."""
    if sympy_mro == bela_mro:
        return None
    missing = [n for n in sympy_mro if n not in bela_mro]
    extra = [n for n in bela_mro if n not in sympy_mro]
    return {
        "sympy": sympy_mro,
        "sympy_bela": bela_mro,
        "missing": missing,
        "extra": extra,
        "order_only": not missing and not extra,
    }


def public_members(cls) -> set[str]:
    try:
        return {a for a in dir(cls) if not a.startswith("_")}
    except Exception:  # noqa: BLE001 - exotic metaclasses
        return set()


def missing_members(a, b) -> list[str]:
    """Public attributes of class ``a`` that class ``b`` lacks: absent from
    ``dir(b)`` and not resolvable by ``getattr`` on the class either."""
    out = []
    for m in sorted(public_members(a) - public_members(b)):
        try:
            getattr(b, m)
        except Exception:  # noqa: BLE001 - AttributeError or a broken descriptor
            out.append(m)
    return out


def constructor_signature(cls):
    """The signature of the nearest explicit ``__new__`` (else ``__init__``)
    below ``object``, with its leading ``cls``/``self`` dropped; None if
    there is none or it has no signature. ``inspect.signature(cls)`` skips
    native (builtin) constructors and reports ``()``; this does not."""
    for attr in ("__new__", "__init__"):
        for base in getattr(cls, "__mro__", ()):
            if base is object:
                break
            meth = base.__dict__.get(attr)
            if meth is not None:
                sig = signature_of(meth)
                if sig and sig[0][1] in ("POSITIONAL_ONLY", "POSITIONAL_OR_KEYWORD"):
                    return sig[1:]
                return sig
    return None


def partition_identity(locations: list[tuple[str, int | None]]):
    """Split (location, bela-object-id) pairs into groups of identical
    objects; missing (None) objects are ignored. Returns sorted partitions
    (largest first) when more than one group exists, else None."""
    groups: dict[int, list[str]] = {}
    for loc, oid in locations:
        if oid is not None:
            groups.setdefault(oid, []).append(loc)
    if len(groups) < 2:
        return None
    parts = [sorted(g) for g in groups.values()]
    return sorted(parts, key=lambda g: (-len(g), g[0]))
