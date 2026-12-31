"""Differential fuzzer, part 8: table-driven cases for every shared operation.

The shared operation table (``crates/bela-native``) has reviewed example
cases for nearly every operation (``just/native/_native_cases.py``, the catalog the
C tests are generated from). A table case starts from one of them and
mutates its arguments type-preservingly:

- expression source strings (``E``, plain strings, matrices ``M``, ``P``
  polys, ``R`` random expressions) are parsed as Python syntax and get one
  to three edits: numbers varied (edge values 0, 1, -1, 2**64 + 1, ...),
  symbols swapped (also for ``Symbol('p', positive=True)`` and friends),
  leaves replaced by oo, zoo, nan, I, pi, ..., subtrees nested in a function
  or replaced by an expression of the core generator, functions swapped
  within their family, tuple elements dropped or repeated;
- Python ints, floats and bools vary within their type; monomial orders
  (``O``) are swapped for others; polynomial domains (``D``) only by
  crossover, since most low-level functions accept only some domains;
- a method's receiver keeps its type (only its expression sources vary);
- an argument can be taken from another case of the same operation, and a
  keyword argument can be dropped.

Fixture objects (domains built from rings, AGCA modules, beams, ...) are
kept as they are; a case refers to them by their path in the original case.
Everything else is JSON, so a table case is an ordinary fuzz case:

    {"desc": ["table", op, case_index, args, kwargs], "kind": "table",
     "op": "@" + op, "arg": None}

Kind ``table-c`` is the same description run through bela's Python
adapter and through the C adapter (``_native_call_as_c``), compared with
each other (``_fuzz_table_run``). Pure: importing this module needs neither
SymPy nor bela.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import ast
import fnmatch
import functools
import json
import random
import re

import _native_case_types as nct

from just.fuzzing._fuzz_allow import C_SKIP

# -- the catalog ----------------------------------------------------------------


@functools.cache
def reviewed() -> dict[str, list]:
    """op -> its reviewed cases ``(args, kwargs)``, in catalog order."""
    import just.capi.gen_capi_native_tests as g
    from just.native import _native_cases

    out: dict[str, list] = {}
    for op, args, kwargs in g.CASES + _native_cases.CASES:
        out.setdefault(op, []).append((list(args), dict(kwargs)))
    out["rubi_integrate"] = [
        ([nct.E(e), nct.E("x")], {})
        for e in (
            "x**3",
            "(2*x+1)**5",
            "sin(2*x)",
            "exp(3*x)",
            "1/(1+x**2)",
            "x*log(x)",
        )
    ]
    return out


@functools.cache
def table_meta() -> dict[str, tuple[str, str]]:
    """Table operation -> (SymPy qualified home, signature text), from the
    built bela (in a project-interpreter subprocess when it is not
    importable here); empty when bela is not built."""
    try:
        import sympy_bela

        return {n: (h, s) for n, h, s in sympy_bela._sympy_bela._native_ops()}
    except ImportError:
        pass
    import subprocess
    from pathlib import Path

    from just.fuzzing._fuzz_run import project_python

    code = (
        "import json, sympy_bela; print(json.dumps({n: [h, s] for n, h, s in "
        "sympy_bela._sympy_bela._native_ops()}))"
    )
    try:
        out = subprocess.run(
            [project_python(), "-c", code],
            capture_output=True,
            text=True,
            check=True,
            cwd=Path(__file__).resolve().parents[2],
        )
    except (OSError, subprocess.CalledProcessError):
        return {}
    return {n: tuple(v) for n, v in json.loads(out.stdout).items()}


@functools.cache
def borrowed() -> dict[str, str]:
    """Functions without a reviewed case -> a function whose cases they
    take: one with the same declared signature, preferably from the same
    module (``dup_gcd(f, g, K)`` takes ``dup_add``'s inputs). Only plain
    functions: a method call dispatches on its receiver, so another class's
    cases would exercise that class's method instead."""
    meta, cases = table_meta(), reviewed()
    by_sig: dict[str, list] = {}
    for n in sorted(cases):
        if n in meta and "." not in n:
            by_sig.setdefault(meta[n][1], []).append(n)
    out = {}
    for n, (home, sig) in sorted(meta.items()):
        if n in cases or "." in n or not home.startswith("sympy.") or sig not in by_sig:
            continue
        module = home.rsplit(".", 1)[0]
        same = [d for d in by_sig[sig] if meta[d][0].rsplit(".", 1)[0] == module]
        out[n] = (same or by_sig[sig])[0]
    return out


@functools.cache
def catalog() -> dict[str, list]:
    """op -> the cases the table source mutates: its reviewed ones, or a
    signature twin's (``borrowed``)."""
    cases = dict(reviewed())
    for n, donor in borrowed().items():
        cases[n] = cases[donor]
    return cases


# op name pattern -> why it is not fuzzed. Checked in order; the first wins.
EXCLUDED = [
    (r"^(plot\w*|PlotGrid.*|.*\.show|.*\.save|preview|print_gtk|pager_print)$",
     "plotting or IO"),
    (r"^(init_printing|init_session|interactive_traversal)$",
     "changes global process state"),
    (r"^(autowrap|ufuncify|binary_function|compile_\w+|.*CodeWrapper.*)$",
     "compiles and loads native code"),
    (r"^(?!is_random$|RandomMatrixPSpace\.|meijerg\.)(.*rand.*|.*random.*|.*shuffle.*)$",
     "unseeded randomness"),
    (r"^(timed|timeit)$", "measures wall time"),
    (r"^(clear_cache|_cache\.\w+|cacheit)$", "clears or inspects the process caches"),
    (r"^(sympify|_obj_slot|_obj_call)$",
     "generic dispatch entry point (fuzzed by the core generator)"),
]  # fmt: skip
SEEDED = {"random_poly", "dup_random", "gf_random", "gf_irreducible",
          "IPolys.gf_random", "IPolys.gf_irreducible"}  # fmt: skip
_EXCLUDED = [(re.compile(p), why) for p, why in EXCLUDED]


def excluded(op: str) -> str | None:
    """Why ``op`` is not fuzzed, or None."""
    if op == "rubi_integrate":
        return None
    home = table_meta().get(op, ("sympy.",))[0]
    if not home.startswith("sympy."):
        return "bela runtime internal (no SymPy counterpart)"
    if op in SEEDED:
        return None
    for pattern, why in _EXCLUDED:
        if pattern.match(op):
            return why
    return None


@functools.cache
def fuzzable() -> list[str]:
    """Catalog operations the table source runs, sorted."""
    return sorted(op for op in catalog() if excluded(op) is None)


def select(patterns=None, modules=None, homes=None) -> list[str]:
    """Fuzzable operations matching any glob in ``patterns`` (``MatrixBase.*``)
    and, with ``modules``, owned by one of them (``physics.mechanics``)."""
    ops = fuzzable()
    if patterns:
        ops = [o for o in ops if any(fnmatch.fnmatchcase(o, p) for p in patterns)]
    if modules:
        homes = homes or {}
        ops = [
            o for o in ops
            if any(module_of(o, homes) == m or module_of(o, homes).startswith(m + ".")
                   for m in modules)
        ]  # fmt: skip
    return ops


def module_of(op: str, homes: dict) -> str:
    """The owning module of a table operation (``polys``, ``physics.mechanics``)."""
    home = homes.get(op, "")
    parts = home.split(".")
    if parts[0] == "sympy_bela":
        return "bela-internal"
    if len(parts) < 3 or parts[0] != "sympy":
        return "unknown"
    if parts[1] in ("physics", "tensor", "matrices", "functions") and len(parts) > 3:
        return ".".join(parts[1:3])
    return parts[1]


# -- JSON codec ----------------------------------------------------------------

# Every argument kind that is a string (E, T, RG, ...), by class name.
_STR_KINDS = {
    c.__name__: c
    for c in vars(nct).values()
    if isinstance(c, type) and issubclass(c, str) and c is not str
}


def _literal_key(key):
    return type(key) in (str, int, float, bool, type(None)) or (
        type(key) is tuple and all(_literal_key(part) for part in key)
    )


def encode(v, path):
    """A JSON form of argument ``v``; unknown objects become path references."""
    if v is None or isinstance(v, (bool, int, float)):
        return v
    if type(v) is str:
        return ["$s", "str", v]
    if isinstance(v, str):
        if _STR_KINDS.get(type(v).__name__) is not type(v):
            return ["$ref", path]
        return ["$s", type(v).__name__, str(v)]
    if isinstance(v, (tuple, list, set, frozenset)) and not isinstance(v, str):
        tag = {tuple: "$tuple", list: "$list", set: "$set", frozenset: "$fset"}.get(
            type(v)
        )
        if tag:
            items = v if tag in ("$tuple", "$list") else sorted(v, key=repr)
            if tag in ("$set", "$fset"):
                return ["$ref", path]  # sorted order would not round-trip identity
            return [tag, [encode(x, [*path, i]) for i, x in enumerate(items)]]
    if type(v) is dict:
        if not all(_literal_key(k) for k in v):
            return ["$ref", path]
        items = [[encode(k, []), encode(x, [])] for k, x in v.items()]
        # Indexed paths in this encoding are not keys in the source mapping.
        return ["$ref", path] if _has_ref(items) else ["$dict", items]
    if type(v) is nct.DP:
        return ["$DP", v.ground, list(v.symbols)]
    if type(v) is nct.X:
        dom = encode(v.dom, [])
        return ["$ref", path] if _has_ref(dom) else ["$X", dom, v.text]
    if type(v) is nct.LT:
        return ["$LT"]
    if type(v) is nct.ST:
        return [
            "$ST",
            v.name,
            [encode(x, [*path, "args", i]) for i, x in enumerate(v.args)],
        ]
    if type(v) is nct.OB:
        return [
            "$OB",
            v.class_key,
            [encode(x, [*path, "args", i]) for i, x in enumerate(v.args)],
            {k: encode(x, [*path, "fields", k]) for k, x in v.fields.items()},
        ]
    return ["$ref", path]


def _at(orig, path):
    for p in path:
        orig = getattr(orig, p) if p in ("args", "fields") else orig[p]
    return orig


def decode(e, original):
    """Argument ``e`` back as a catalog value; ``original`` is (args, kwargs)."""
    if e is None or isinstance(e, (bool, int, float)):
        return e
    tag = e[0]
    if tag == "$s":
        return str(e[2]) if e[1] == "str" else _STR_KINDS[e[1]](e[2])
    if tag == "$tuple":
        return tuple(decode(x, original) for x in e[1])
    if tag == "$list":
        return [decode(x, original) for x in e[1]]
    if tag == "$dict":
        return {decode(k, original): decode(v, original) for k, v in e[1]}
    if tag == "$DP":
        return nct.DP(e[1], *e[2])
    if tag == "$X":
        return nct.X(decode(e[1], original), e[2])
    if tag == "$LT":
        return nct.LT()
    if tag == "$ST":
        return nct.ST(e[1], *(decode(x, original) for x in e[2]))
    if tag == "$OB":
        return nct.OB(
            e[1],
            *(decode(x, original) for x in e[2]),
            **{k: decode(x, original) for k, x in e[3].items()},
        )
    if tag == "$ref":
        args, kwargs = original
        where, *rest = e[1]
        return _at(kwargs[where] if isinstance(where, str) else args[where], rest)
    raise ValueError(f"bad table argument {e!r}")


def original_case(desc):
    _, op, idx, _, _ = desc
    return catalog()[op][idx]


def decode_case(desc):
    """``(op, args, kwargs)`` of a table description."""
    _, op, idx, args, kwargs = desc
    orig = catalog()[op][idx] if _has_ref([args, kwargs]) else ((), {})
    return (
        op,
        [decode(a, orig) for a in args],
        {k: decode(v, orig) for k, v in kwargs.items()},
    )


def encode_case(op, idx):
    args, kwargs = catalog()[op][idx]
    return (
        [encode(a, [i]) for i, a in enumerate(args)],
        {k: encode(v, [k]) for k, v in kwargs.items()},
    )


# -- mutation -------------------------------------------------------------------

EDGE_INTS = [0, 1, -1, 2, -2, 3, 4, 10]
BIG_INTS = [2**64 + 1, -(2**31), 10**20]
EDGE_FLOATS = [0.0, 0.5, -1.5, 1e-20, 2.0e10, 1.0]
SPECIAL = ["oo", "-oo", "zoo", "nan", "I", "pi", "E", "S.Half", "0", "1", "-1",
           "Rational(-3, 2)", "Float('0.5')", "sqrt(2)", "2**64 + 1"]  # fmt: skip
SYMBOL_SOURCES = ["x", "y", "z", "t", "Symbol('p', positive=True)",
                  "Symbol('n', negative=True)", "Symbol('r', real=True)",
                  "Symbol('k', integer=True)", "Symbol('w', nonzero=True)",
                  "Symbol('A', commutative=False)"]  # fmt: skip
WRAPS = ["sin({})", "exp({})", "log({})", "sqrt({})", "Abs({})", "({}) + 1",
         "({})*x", "({})**2", "-({})", "1/({})", "({})**Rational(1, 3)", "cos({})"]  # fmt: skip
FAMILIES = [
    ["sin", "cos", "tan", "cot", "sec", "csc"],
    ["sinh", "cosh", "tanh", "coth", "sech", "csch"],
    ["asin", "acos", "atan", "acot"],
    ["exp", "log", "sqrt", "cbrt"],
    ["gamma", "loggamma", "factorial", "digamma"],
    ["erf", "erfc", "erfi"],
    ["floor", "ceiling", "frac", "sign", "Abs", "re", "im"],
    ["besselj", "bessely", "besseli", "besselk"],
    ["Min", "Max"],
    ["Eq", "Ne", "Lt", "Le", "Gt", "Ge"],
    ["And", "Or", "Xor"],
]
_FAMILY = {f: fam for fam in FAMILIES for f in fam}
ORDERS = ["lex", "grlex", "grevlex", "ilex", "igrlex", "igrevlex"]
_CONSTANT_NAMES = {"oo", "zoo", "nan", "pi", "E", "I", "S", "true", "false",
                   "True", "False", "None", "EulerGamma", "GoldenRatio", "Catalan"}  # fmt: skip
_SYMBOL_NAME = re.compile(r"^[A-Za-z]\w{0,2}$")


def _expr_nodes(tree):
    """(node, parent, field, index) for each expression node, outermost first."""
    out = []

    def walk(node, parent, field, index):
        if isinstance(node, ast.expr):
            out.append((node, parent, field, index))
        for f, value in ast.iter_fields(node):
            if isinstance(value, list):
                for i, v in enumerate(value):
                    if isinstance(v, ast.AST):
                        walk(v, node, f, i)
            elif isinstance(value, ast.AST):
                walk(value, node, f, None)

    walk(tree, None, None, None)
    return out


def _is_func_name(node, parent, field):
    return (
        isinstance(node, ast.Name) and isinstance(parent, ast.Call) and field == "func"
    )


def _set(parent, field, index, new):
    if index is None:
        setattr(parent, field, new)
    else:
        getattr(parent, field)[index] = new


def _parse_src(text):
    try:
        return ast.parse(text.strip(), mode="eval")
    except (SyntaxError, ValueError):
        return None


def _gen_expr(rng):
    from just.fuzzing import _fuzz_gen

    return _fuzz_gen.source(_fuzz_gen.expr(rng, rng.choice([1, 1, 2]), True))


def mutate_source(rng, text: str, *, names_ok=True) -> str:
    """One type-preserving edit of a Python-syntax expression source."""
    tree = _parse_src(text)
    if tree is None:
        return text
    nodes = [n for n in _expr_nodes(tree) if n[1] is not None]
    if not nodes:
        return text
    numbers = [n for n in nodes if isinstance(n[0], ast.Constant)
               and isinstance(n[0].value, (int, float)) and not isinstance(n[0].value, bool)]  # fmt: skip
    symbols = [n for n in nodes if isinstance(n[0], ast.Name) and not _is_func_name(*n[:3])
               and n[0].id not in _CONSTANT_NAMES and _SYMBOL_NAME.match(n[0].id)]  # fmt: skip
    calls = [n for n in nodes if isinstance(n[0], ast.Call)
             and isinstance(n[0].func, ast.Name) and n[0].func.id in _FAMILY]  # fmt: skip
    seqs = [n for n in nodes if isinstance(n[0], (ast.Tuple, ast.List)) and n[0].elts]
    exprs = [n for n in nodes if not _is_func_name(*n[:3])
             and not isinstance(n[0], (ast.Tuple, ast.List, ast.Starred, ast.keyword))]  # fmt: skip
    if not names_ok:  # only numbers are safe (names may be labels)
        symbols, calls, seqs, exprs = [], [], [], []
    choices = []
    if numbers:
        choices += [(4, "number")]
    if symbols:
        choices += [(3, "symbol")]
    if exprs:
        choices += [(2, "special"), (2, "wrap"), (1.5, "replace")]
    if calls:
        choices += [(1.5, "func")]
    if seqs:
        choices += [(1, "seq")]
    if not choices:
        return text
    from just.fuzzing._fuzz_gen import _weighted

    what = _weighted(rng, choices)
    if what == "number":
        node, parent, field, index = rng.choice(numbers)
        v = node.value
        if isinstance(v, float):
            new = repr(rng.choice(EDGE_FLOATS))
        else:
            r = rng.random()
            new = str(
                rng.choice(BIG_INTS) if r < 0.08
                else v + rng.choice([-1, 1]) if r < 0.4
                else rng.choice(EDGE_INTS)
            )  # fmt: skip
            # The corpus requires a changed descriptor. Keep successful
            # historical mutations stable, but replace a sampled no-op.
            if not names_ok and new == str(v):
                new = str(v + 1)
        _set(parent, field, index, ast.parse(new, mode="eval").body)
    elif what == "symbol":
        node, parent, field, index = rng.choice(symbols)
        present = sorted({n[0].id for n in symbols} - {node.id})
        pool = present * 2 + SYMBOL_SOURCES if present else SYMBOL_SOURCES
        _set(parent, field, index, ast.parse(rng.choice(pool), mode="eval").body)
    elif what == "special":
        _node, parent, field, index = rng.choice(exprs)
        _set(parent, field, index, ast.parse(rng.choice(SPECIAL), mode="eval").body)
    elif what == "wrap":
        node, parent, field, index = rng.choice(exprs)
        wrapped = rng.choice(WRAPS).format(ast.unparse(node))
        _set(parent, field, index, ast.parse(wrapped, mode="eval").body)
    elif what == "replace":
        _node, parent, field, index = rng.choice(exprs)
        _set(parent, field, index, ast.parse(_gen_expr(rng), mode="eval").body)
    elif what == "func":
        node = rng.choice(calls)[0]
        fam = [f for f in _FAMILY[node.func.id] if f != node.func.id]
        node.func = ast.Name(rng.choice(fam), ast.Load())
    elif what == "seq":
        node = rng.choice(seqs)[0]
        r = rng.random()
        if r < 0.45 and len(node.elts) > 1:
            node.elts.pop(rng.randrange(len(node.elts)))
        elif r < 0.9:
            i = rng.randrange(len(node.elts))
            node.elts.insert(i, node.elts[i])
        else:
            node.elts.clear()
    try:
        return ast.unparse(ast.fix_missing_locations(tree))
    except Exception:  # noqa: BLE001 - an unparsable edit keeps the original
        return text


_SOURCE_KINDS = {"E", "str", "M", "SM", "P", "R"}


def _leaves(e, path=()):
    """(path, encoded leaf) of an encoded argument that mutation may touch."""
    if e is None or isinstance(e, (bool, int, float)) or e[0] == "$s":
        yield path, e
    elif e[0] in ("$tuple", "$list"):
        for i, x in enumerate(e[1]):
            yield from _leaves(x, (*path, 1, i))
    elif e[0] == "$dict":
        # Dictionary keys are structural: mutating one can overwrite another.
        for i, (_, value) in enumerate(e[1]):
            yield from _leaves(value, (*path, 1, i, 1))
    elif e[0] in ("$ST", "$OB"):
        for i, x in enumerate(e[2]):
            yield from _leaves(x, (*path, 2, i))
        if e[0] == "$OB":
            for k, x in e[3].items():
                yield from _leaves(x, (*path, 3, k))


def _put(e, path, new):
    if not path:
        return new
    out = dict(e) if isinstance(e, dict) else list(e)
    out[path[0]] = _put(out[path[0]], path[1:], new)
    return out


def mutate_leaf(rng, leaf, depth):
    """A type-preserving variant of one encoded leaf (or the leaf itself)."""
    if leaf is None:
        return None
    if isinstance(leaf, bool):
        return (not leaf) if rng.random() < 0.5 else leaf
    if isinstance(leaf, int):
        r = rng.random()
        if r < 0.05:
            return rng.choice(BIG_INTS)
        if r < 0.45:
            return leaf + rng.choice([-1, 1])
        return rng.choice(EDGE_INTS)
    if isinstance(leaf, float):
        return rng.choice(EDGE_FLOATS)
    _, kind, text = leaf
    if kind in _SOURCE_KINDS:
        # Top-level sources may swap names; nested ones (fixture fields,
        # names) only vary numbers.
        new = mutate_source(rng, text, names_ok=depth == 0 or kind not in ("str", "T"))
        return ["$s", kind, new]
    if kind == "O":
        return ["$s", "O", rng.choice(ORDERS)]
    return leaf


def mutate(rng, op, idx, args, kwargs):
    """1-3 edits of an encoded case (the catalog case itself when none apply)."""
    cases = catalog()[op]
    for _ in range(rng.choice([1, 1, 1, 2, 2, 3])):
        slots = [("a", i) for i in range(len(args))] + [("k", k) for k in kwargs]
        if not slots:
            break
        r = rng.random()
        where, key = rng.choice(slots)
        if r < 0.12 and len(cases) > 1:
            # Crossover: the same position from another case of this operation.
            other_idx = rng.randrange(len(cases))
            oargs, okw = encode_case(op, other_idx)
            src = oargs[key] if where == "a" and key < len(oargs) else okw.get(key)
            if src is not None and not _has_ref(src):
                if where == "a":
                    args[key] = src
                else:
                    kwargs[key] = src
            continue
        if r < 0.17 and where == "k":
            del kwargs[key]
            continue
        target = args[key] if where == "a" else kwargs[key]
        leaves = list(_leaves(target))
        if where == "a" and key == 0 and "." in op:
            # A method's receiver keeps its type: only its sources vary.
            leaves = [
                (p, x)
                for p, x in leaves
                if isinstance(x, list) and x[1] in _SOURCE_KINDS
            ]
        if not leaves:
            continue
        path, leaf = rng.choice(leaves)
        receiver = where == "a" and key == 0 and "." in op
        # A plain-string receiver may name a domain or class: numbers only.
        depth = len(path) + receiver
        new = _put(target, path, mutate_leaf(rng, leaf, depth))
        if where == "a":
            args[key] = new
        else:
            kwargs[key] = new
    return args, kwargs


def _has_ref(e):
    if isinstance(e, dict):
        return any(_has_ref(value) for value in e.values())
    return isinstance(e, list) and (e[:1] == ["$ref"] or any(_has_ref(x) for x in e))


def case(rng: random.Random, ops: list[str], c_fraction: float = 0.1) -> dict:
    """One table case: an operation (uniform over ``ops``), one of its
    catalog cases, mutated (unchanged one time in ten)."""
    op = rng.choice(ops)
    idx = rng.randrange(len(catalog()[op]))
    args, kwargs = encode_case(op, idx)
    if rng.random() > 0.1:
        args, kwargs = mutate(rng, op, idx, args, kwargs)
    via_c = rng.random() < c_fraction and op not in C_SKIP and op != "rubi_integrate"
    return {
        "desc": ["table", op, idx, args, kwargs],
        "kind": "table-c" if via_c else "table",
        "op": ("@C:" if via_c else "@") + op,
        "arg": None,
    }


# -- reproducers ------------------------------------------------------------------


def py_repr(v) -> str:
    """Python source of a catalog value, keeping argument kinds (``E('x')``)."""
    if isinstance(v, str):
        name = type(v).__name__
        return f"{name}({str(v)!r})" if name in _STR_KINDS else repr(str(v))
    if isinstance(v, tuple):
        inner = ", ".join(py_repr(x) for x in v)
        return f"({inner},)" if len(v) == 1 else f"({inner})"
    if isinstance(v, list):
        return "[" + ", ".join(py_repr(x) for x in v) + "]"
    if isinstance(v, dict):
        return (
            "{" + ", ".join(f"{py_repr(k)}: {py_repr(x)}" for k, x in v.items()) + "}"
        )
    return repr(v)


def _readable(v) -> str:
    """The argument as it reads in a user's call (sources unquoted)."""
    if isinstance(v, (nct.M, nct.SM)):
        return f"Matrix({v})"
    if isinstance(v, nct.P):
        return f"Poly({v})"
    if isinstance(v, nct.D):
        return f"domain {str(v)!r}"
    if isinstance(v, (nct.T, nct.O, nct.C, nct.K)):
        return repr(str(v))
    if isinstance(v, str):
        return str(v)
    if isinstance(v, tuple):
        inner = ", ".join(_readable(x) for x in v)
        return f"({inner},)" if len(v) == 1 else f"({inner})"
    if isinstance(v, list):
        return "[" + ", ".join(_readable(x) for x in v) + "]"
    return repr(v)


def call_source(desc) -> str:
    """The case as one readable line (``Expr.series(sin(x), x, 0, 4)`` style)."""
    op, args, kwargs = decode_case(desc)
    parts = [_readable(a) for a in args]
    parts += [f"{k}={_readable(v)}" for k, v in kwargs.items()]
    if "." in op and args:
        cls, meth = op.rsplit(".", 1)
        return f"({parts[0]}).{meth}({', '.join(parts[1:])})  # {cls}.{meth}"
    return f"{op}({', '.join(parts)})"


def exact_source(desc) -> str:
    """The catalog runner's call, exactly (``call(M, op, args, kwargs)``)."""
    op, args, kwargs = decode_case(desc)
    return f"call(M, {op!r}, {py_repr(args)}, {py_repr(kwargs)})"


# -- minimization -----------------------------------------------------------------


def cost(desc) -> int:
    return len(json.dumps(desc[3:], sort_keys=True))


def _source_shrinks(text):
    """Smaller sources: each subtree in place of its parent node, or a leaf."""
    tree = _parse_src(text)
    if tree is None:
        return
    for i, (node, parent, field, index) in enumerate(_expr_nodes(tree)):
        if parent is None or _is_func_name(node, parent, field):
            continue
        subs = [c for c in ast.iter_child_nodes(node) if isinstance(c, ast.expr)
                and not _is_func_name(c, node, "func" if c is getattr(node, "func", None) else "")]  # fmt: skip
        for cand in [
            *subs,
            ast.Constant(0),
            ast.Constant(1),
            ast.Name("x", ast.Load()),
        ]:
            t2 = ast.parse(text.strip(), mode="eval")
            n2 = _expr_nodes(t2)[i]
            _set(n2[1], n2[2], n2[3], cand)
            try:
                out = ast.unparse(t2)
            except Exception:  # noqa: BLE001, S112 - an unparsable candidate
                continue
            if len(out) < len(text.strip()):
                yield out


def _candidates(desc, phase):
    tag, op, idx, args, kwargs = desc
    oargs, okw = encode_case(op, idx)
    if phase == 0:
        # Revert edits (cost may grow: closer to a reviewed case is simpler).
        for i, a in enumerate(args):
            if i < len(oargs) and a != oargs[i]:
                yield (
                    [tag, op, idx, [*args[:i], oargs[i], *args[i + 1 :]], kwargs],
                    False,
                )
        for k, v in kwargs.items():
            if k in okw and v != okw[k]:
                yield [tag, op, idx, args, {**kwargs, k: okw[k]}], False
        return
    # Then drop keywords and simplify sources and integers.
    for k in kwargs:
        yield [tag, op, idx, args, {k2: v for k2, v in kwargs.items() if k2 != k}], True
    for where, container in (("a", args), ("k", kwargs)):
        keys = range(len(container)) if where == "a" else list(container)
        for key in keys:
            if where == "a" and key == 0 and "." in op:
                continue  # a method's receiver keeps its type and value
            for path, leaf in _leaves(container[key]):
                if isinstance(leaf, list) and leaf[1] in _SOURCE_KINDS:
                    for small in _source_shrinks(leaf[2]):
                        new = _put(container[key], path, ["$s", leaf[1], small])
                        if where == "a":
                            yield (
                                [
                                    tag,
                                    op,
                                    idx,
                                    [*args[:key], new, *args[key + 1 :]],
                                    kwargs,
                                ],
                                True,
                            )
                        else:
                            yield [tag, op, idx, args, {**kwargs, key: new}], True
                elif (
                    isinstance(leaf, int)
                    and not isinstance(leaf, bool)
                    and abs(leaf) > 2
                ):
                    for small in (0, 1, 2, leaf // 2):
                        new = _put(container[key], path, small)
                        if where == "a":
                            yield (
                                [
                                    tag,
                                    op,
                                    idx,
                                    [*args[:key], new, *args[key + 1 :]],
                                    kwargs,
                                ],
                                True,
                            )
                        else:
                            yield [tag, op, idx, args, {**kwargs, key: new}], True


def shrink_case(c: dict, fails, *, max_tries=250, deadline=None) -> tuple[dict, int]:
    """Greedy: revert edits that are not needed, then simplify sources."""
    import time

    best, tries, seen = c["desc"], 0, set()
    for phase in (0, 1):
        improved = True
        while improved:
            improved = False
            for cand, needs_smaller in _candidates(best, phase):
                sig = json.dumps(cand, sort_keys=True)
                if sig in seen or (needs_smaller and cost(cand) >= cost(best)):
                    continue
                seen.add(sig)
                if tries >= max_tries or (deadline and time.monotonic() > deadline):
                    return {**c, "desc": best}, tries
                tries += 1
                if fails({**c, "desc": cand}):
                    best, improved = cand, True
                    break
    return {**c, "desc": best}, tries
