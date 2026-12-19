"""Differential fuzzer, part 1: a seeded grammar of library-independent cases.

An expression is a *description*: a nested JSON-ready list such as
``["add", ["sym", "x"], ["fn", "sin", ["const", "pi"]]]``. ``build(desc, M)``
constructs it with a library module ``M`` (``sympy`` or ``sympy_bela``) through
the public API only, so both libraries build the same object from one
description and nothing is converted between them. ``source(desc)`` is the
same construction as Python source, for regression tests.

Each description has a *kind*: ``expr`` (scalar), ``bool`` (relationals and
Boolean functions), ``set``, ``matrix`` or ``poly``. A case is
``{"desc", "kind", "op", "arg"}``; ``case(seed, i)`` is case ``i`` of a
campaign, generated from its own RNG so any case can be regenerated alone.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import random

# name -> assumptions; weighted toward plain symbols (common usage).
SYMBOLS = {
    "x": {},
    "y": {},
    "z": {},
    "p": {"positive": True},
    "n": {"negative": True},
    "r": {"real": True},
    "k": {"integer": True},
    "m": {"integer": True, "nonnegative": True},
    "q": {"rational": True},
    "w": {"nonzero": True},
    "e": {"even": True},
    "o": {"odd": True},
    "c": {"complex": True, "finite": True},
    "A": {"commutative": False},
    "B": {"commutative": False},
}
COMMON_SYMBOLS = ["x", "x", "x", "y", "y", "z", "p", "r", "k"]
RARE_SYMBOLS = ["n", "m", "q", "w", "e", "o", "c", "A", "B"]

CONSTS = ["pi", "E", "I", "oo", "-oo", "zoo", "nan", "EulerGamma", "GoldenRatio"]
INTS = [0, 1, 1, 2, 2, 3, -1, -1, -2, 4, 5, 6, 10, 12, -7, 100, 2**64 + 1]
RATS = [(1, 2), (-1, 2), (1, 3), (2, 3), (3, 4), (-5, 6), (7, 3)]
FLOATS = ["0.5", "1.0", "-2.5", "3.14159", "1e-20", "2.0e+10", "0.1", "-0.0"]
FLOAT_PRECS = [None, None, None, 5, 30, 60]

# Elementary functions, weighted toward the everyday ones.
FUNCS1_COMMON = ["sin", "cos", "exp", "log", "sqrt", "tan", "Abs"]
FUNCS1 = [
    "asin", "acos", "atan", "acot", "sec", "csc", "cot",
    "sinh", "cosh", "tanh", "coth", "asinh", "acosh", "atanh",
    "cbrt", "sign", "re", "im", "arg", "conjugate", "floor", "ceiling",
    "frac", "Heaviside", "factorial", "gamma", "loggamma", "digamma",
    "erf", "erfc", "erfi", "zeta", "LambertW", "Ei", "Si", "Ci", "li",
    "fresnels", "fresnelc", "airyai", "elliptic_k", "dirichlet_eta",
    "polylog_2", "catalan", "fibonacci", "harmonic", "DiracDelta",
    "exp_polar", "sinc", "acoth", "asec", "acsc", "sech", "csch",
]  # fmt: skip
FUNCS2 = [
    "atan2", "log", "Min", "Max", "Mod", "binomial", "gamma_lower",
    "uppergamma","besselj", "bessely", "besseli", "besselk",
    "polygamma", "beta", "rf", "ff", "chebyshevt", "legendre", "hermite",
    "laguerre", "zeta", "root", "assoc_legendre_1",
]  # fmt: skip
RELS = ["Eq", "Ne", "Lt", "Le", "Gt", "Ge"]
BOOLS = ["And", "Or", "Not", "Xor", "Implies", "Equivalent", "ITE"]


def _weighted(rng: random.Random, table):
    """A choice from [(weight, value), ...]."""
    total = sum(w for w, _ in table)
    r = rng.random() * total
    for w, v in table:
        r -= w
        if r < 0:
            return v
    return table[-1][1]


def symbol(rng: random.Random, commutative_only=False) -> list:
    pool = COMMON_SYMBOLS if rng.random() < 0.8 else RARE_SYMBOLS
    name = rng.choice(pool)
    if commutative_only and SYMBOLS[name].get("commutative") is False:
        name = "x"
    return ["sym", name]


def number(rng: random.Random) -> list:
    return _weighted(
        rng,
        [
            (5, lambda: ["int", rng.choice(INTS)]),
            (2, lambda: ["rat", *rng.choice(RATS)]),
            (1.5, lambda: ["float", rng.choice(FLOATS), rng.choice(FLOAT_PRECS)]),
            (1.5, lambda: ["const", rng.choice(CONSTS[:3] * 3 + CONSTS[3:])]),
        ],
    )()


def leaf(rng: random.Random, comm=False) -> list:
    return symbol(rng, comm) if rng.random() < 0.55 else number(rng)


def expr(rng: random.Random, depth: int, comm=False) -> list:
    """A random scalar expression description."""
    if depth <= 0 or rng.random() < 0.2:
        return leaf(rng, comm)

    def sub():
        return expr(rng, depth - 1, comm)

    kind = _weighted(
        rng,
        [
            (6, "add"),
            (6, "mul"),
            (2, "sub"),
            (3, "div"),
            (4, "pow"),
            (1, "neg"),
            (5, "f1c"),
            (2, "f1"),
            (1.5, "f2"),
            (0.7, "pw"),
        ],
    )
    if kind in ("add", "mul"):
        return [kind] + [sub() for _ in range(rng.choice([2, 2, 2, 3]))]
    if kind in ("sub", "div"):
        return [kind, sub(), sub()]
    if kind == "pow":
        # Mostly small integer or rational exponents, as in real code.
        r = rng.random()
        if r < 0.5:
            ex = ["int", rng.choice([2, 2, 3, -1, -2, 4])]
        elif r < 0.7:
            ex = ["rat", *rng.choice([(1, 2), (-1, 2), (1, 3), (3, 2)])]
        else:
            ex = sub()
        return ["pow", sub(), ex]
    if kind == "neg":
        return ["neg", sub()]
    if kind == "f1c":
        return ["fn", rng.choice(FUNCS1_COMMON), sub()]
    if kind == "f1":
        return ["fn", rng.choice(FUNCS1), sub()]
    if kind == "f2":
        return ["fn", rng.choice(FUNCS2), sub(), sub()]
    return ["pw", sub(), relational(rng, depth - 1), sub()]


def relational(rng: random.Random, depth: int) -> list:
    d = max(depth, 0)
    return ["rel", rng.choice(RELS), expr(rng, d, True), expr(rng, d, True)]


def boolean(rng: random.Random, depth: int) -> list:
    if depth <= 0 or rng.random() < 0.4:
        if rng.random() < 0.2:
            return ["bconst", rng.choice(["true", "false"])]
        if rng.random() < 0.3:
            return ["sym", rng.choice(["x", "y", "z"])]  # Symbols are Booleans
        return relational(rng, max(depth - 1, 1))
    op = rng.choice(BOOLS)
    n = {"Not": 1, "Implies": 2, "ITE": 3}.get(op, rng.choice([2, 2, 3]))
    return ["bool", op] + [boolean(rng, depth - 1) for _ in range(n)]


def interval_end(rng: random.Random) -> list:
    return _weighted(
        rng,
        [
            (6, lambda: ["int", rng.choice([-3, -1, 0, 1, 2, 5])]),
            (2, lambda: ["rat", *rng.choice(RATS)]),
            (2, lambda: ["const", rng.choice(["oo", "-oo", "pi"])]),
            (1, lambda: ["sym", rng.choice(["x", "p", "r"])]),
        ],
    )()


def set_(rng: random.Random, depth: int) -> list:
    if depth <= 0 or rng.random() < 0.45:
        return _weighted(
            rng,
            [
                (
                    4,
                    lambda: [
                        "interval",
                        interval_end(rng),
                        interval_end(rng),
                        rng.random() < 0.3,
                        rng.random() < 0.3,
                    ],
                ),
                (
                    3,
                    lambda: (
                        ["finiteset"]
                        + [leaf(rng, True) for _ in range(rng.randint(0, 3))]
                    ),
                ),
                (
                    1.5,
                    lambda: [
                        "sconst",
                        rng.choice(
                            ["Reals", "Integers", "Naturals", "EmptySet", "Complexes"]
                        ),
                    ],
                ),
            ],
        )()
    op = rng.choice(["Union", "Intersection", "Complement", "SymmetricDifference"])
    return ["setop", op, set_(rng, depth - 1), set_(rng, depth - 1)]


def matrix(rng: random.Random, depth: int) -> list:
    n = rng.choice([1, 2, 2, 2, 3])
    m = n if rng.random() < 0.85 else rng.choice([1, 2, 3])

    def entry():
        if rng.random() < 0.6:
            return ["int", rng.choice([0, 0, 1, 1, 2, -1, 3, 5])]
        return expr(rng, min(depth, 1), True)

    return ["matrix", n, m, [entry() for _ in range(n * m)]]


def poly(rng: random.Random, depth: int) -> list:
    """A univariate (sometimes bivariate) polynomial over ZZ/QQ."""
    gens = ["x"] if rng.random() < 0.8 else ["x", "y"]
    terms = []
    for _ in range(rng.randint(1, 4)):
        c = (
            ["int", rng.choice([1, 1, 2, -1, -3, 4, 6])]
            if rng.random() < 0.85
            else ["rat", *rng.choice(RATS)]
        )
        mono = [c]
        for g in gens:
            d = rng.choice([0, 1, 1, 2, 3, 4])
            if d:
                mono.append(["pow", ["sym", g], ["int", d]])
        terms.append(["mul", *mono] if len(mono) > 1 else c)
    body = ["add", *terms] if len(terms) > 1 else terms[0]
    if rng.random() < 0.3:
        body = ["mul", body, ["add", ["sym", "x"], ["int", rng.choice([-2, -1, 1, 3])]]]
    return ["poly", body, *gens]


# -- operations ---------------------------------------------------------------

# kind -> [(weight, op)]. Construction ops weigh most: every later operation
# starts from a constructed expression.
OPS = {
    "expr": [
        (6, "srepr"),
        (3, "str"),
        (2, "args"),
        (4, "assumptions"),
        (1, "eq_rebuild"),
        (1, "free_symbols"),
        (4, "expand"),
        (3, "simplify"),
        (2, "factor"),
        (2, "cancel"),
        (2, "together"),
        (1, "apart"),
        (1.5, "collect"),
        (3, "subs"),
        (1, "xreplace"),
        (3, "diff"),
        (1.5, "integrate"),
        (1.5, "series"),
        (0.7, "nseries"),
        (1.5, "limit"),
        (1.5, "solve"),
        (1.5, "solveset"),
        (3, "evalf"),
        (1, "N"),
        (2, "latex"),
        (1.5, "pretty_unicode"),
        (1.5, "pretty_ascii"),
        (1, "as_real_imag"),
        (1, "trigsimp"),
        (1, "powsimp"),
        (1, "radsimp"),
    ],
    "bool": [
        (4, "srepr"),
        (2, "str"),
        (1, "args"),
        (1, "subs"),
        (1, "simplify"),
        (1, "simplify_logic"),
        (1, "to_cnf"),
        (1, "latex"),
        (1, "pretty_unicode"),
        (1, "free_symbols"),
    ],
    "set": [
        (4, "srepr"),
        (2, "str"),
        (2, "contains"),
        (1, "set_union"),
        (1, "set_intersect"),
        (1, "set_complement"),
        (1, "set_measure"),
        (1, "set_inf_sup"),
        (1, "set_boundary"),
        (1, "latex"),
        (1, "pretty_unicode"),
        (0.5, "subs"),
    ],
    "matrix": [
        (3, "srepr"),
        (1, "str"),
        (3, "det"),
        (2, "inv"),
        (2, "rref"),
        (2, "eigenvals"),
        (1, "charpoly"),
        (1, "rank"),
        (1, "transpose_mul"),
        (1, "matrix_pow"),
        (1, "latex"),
        (1, "pretty_unicode"),
        (1, "subs"),
    ],
    "poly": [
        (3, "srepr"),
        (1, "str"),
        (2, "poly_div"),
        (2, "poly_gcd"),
        (2, "factor_list"),
        (2, "roots"),
        (1, "all_coeffs"),
        (1, "degree"),
        (1, "poly_diff"),
        (1, "sqf_list"),
        (1, "latex"),
    ],
}
KINDS = [(70, "expr"), (10, "bool"), (8, "set"), (6, "matrix"), (6, "poly")]
EVALF_PRECS = [2, 5, 15, 30, 50]


def all_ops() -> list[str]:
    return sorted({op for table in OPS.values() for _, op in table})


def op_arg(rng: random.Random, op: str):
    """The operation's extra (JSON) argument, if it takes one."""
    if op in ("subs", "xreplace"):
        target = symbol(rng, True)
        value = number(rng) if rng.random() < 0.6 else expr(rng, 1, True)
        return [target, value]
    if op in ("evalf", "N"):
        return rng.choice(EVALF_PRECS)
    if op == "limit":
        return [rng.choice(["0", "0", "oo", "-oo", "1"]), rng.choice(["+", "-", "+-"])]
    if op == "series":
        return [rng.choice(["0", "0", "1", "oo"]), rng.choice([2, 3, 4, 6])]
    if op == "contains":
        return number(rng) if rng.random() < 0.8 else symbol(rng, True)
    if op in ("set_union", "set_intersect", "set_complement"):
        return set_(rng, 1)
    if op in ("poly_div", "poly_gcd"):
        return poly(rng, 1)
    if op == "matrix_pow":
        return rng.choice([2, 3, -1, 0])
    if op == "diff":
        return rng.choice(["x", "x", "x", "y", "p"])
    return None


def case(
    seed: int,
    index: int,
    ops: list[str] | None = None,
    depth: int = 3,
    kinds: list[str] | None = None,
    table_ops: list[str] | None = None,
    c_fraction: float = 0.1,
) -> dict:
    """Case ``index`` of campaign ``seed`` (deterministic; independent of others).

    ``ops`` restricts the hand-written operations and ``kinds`` the kinds of
    object; kinds with none of the operations are skipped. ``table_ops`` are
    the shared-table operations of kind ``table`` (``_fuzz_table``; default:
    all fuzzable ones, none when only ``ops`` are given), ``c_fraction`` the
    share of table cases compared between the Python and C adapters.
    """
    rng = random.Random(f"bela-fuzz:{seed}:{index}")
    kinds = KINDS if kinds is None else [(w, k) for w, k in KINDS if k in kinds]
    if table_ops is None:
        table_ops = [] if ops is not None else _table.fuzzable()
    if ops is not None:
        kinds = [
            (w, k) for w, k in kinds if k == "table" or any(o in ops for _, o in OPS[k])
        ]
    if not table_ops:
        kinds = [(w, k) for w, k in kinds if k != "table"]
    if not kinds:
        raise ValueError(f"no kind supports the operations {ops}")
    kind = _weighted(rng, kinds)
    if kind == "table":
        return _table.case(rng, table_ops, c_fraction)
    d = rng.choice([1, 2, 2, 3, 3, depth])
    desc = {
        "expr": lambda: expr(rng, d, rng.random() < 0.9),
        "bool": lambda: boolean(rng, min(d, 2)),
        "set": lambda: set_(rng, min(d, 2)),
        "matrix": lambda: matrix(rng, d),
        "poly": lambda: poly(rng, d),
        **{k: (lambda g=g: g(rng, d)) for k, g in _mods.GENERATORS.items()},
    }[kind]()
    table = OPS[kind] if ops is None else [(w, o) for w, o in OPS[kind] if o in ops]
    op = _weighted(rng, table)
    if op in _mods_ops.MOD_OPS:
        arg = _mods_ops.op_arg(rng, op, desc)
    else:
        arg = op_arg(rng, op)
    return {"desc": desc, "kind": kind, "op": op, "arg": arg}


# -- construction ---------------------------------------------------------------

_SPECIAL_FUNCS = {
    "polylog_2": lambda M, a: M.polylog(2, a),
    "gamma_lower": lambda M, a, b: M.lowergamma(a, b),
    "assoc_legendre_1": lambda M, a, b: M.assoc_legendre(a, 1, b),
}


def build(d, M):
    """Construct description ``d`` with library module ``M``."""
    t = d[0]
    if t == "sym":
        return M.Symbol(d[1], **SYMBOLS[d[1]])
    if t == "int":
        return M.Integer(d[1])
    if t == "rat":
        return M.Rational(d[1], d[2])
    if t == "float":
        return M.Float(d[1]) if d[2] is None else M.Float(d[1], d[2])
    if t == "const":
        return -M.oo if d[1] == "-oo" else getattr(M, d[1])
    if t == "add":
        out = build(d[1], M)
        for a in d[2:]:
            out = out + build(a, M)
        return out
    if t == "mul":
        out = build(d[1], M)
        for a in d[2:]:
            out = out * build(a, M)
        return out
    if t == "sub":
        return build(d[1], M) - build(d[2], M)
    if t == "div":
        return build(d[1], M) / build(d[2], M)
    if t == "pow":
        return build(d[1], M) ** build(d[2], M)
    if t == "neg":
        return -build(d[1], M)
    if t == "fn":
        args = [build(a, M) for a in d[2:]]
        if d[1] in _SPECIAL_FUNCS:
            return _SPECIAL_FUNCS[d[1]](M, *args)
        return getattr(M, d[1])(*args)
    if t == "pw":
        return M.Piecewise((build(d[1], M), build(d[2], M)), (build(d[3], M), True))
    if t == "rel":
        return getattr(M, d[1])(build(d[2], M), build(d[3], M))
    if t == "bconst":
        return M.true if d[1] == "true" else M.false
    if t == "bool":
        return getattr(M, d[1])(*[build(a, M) for a in d[2:]])
    if t == "interval":
        return M.Interval(build(d[1], M), build(d[2], M), d[3], d[4])
    if t == "finiteset":
        return M.FiniteSet(*[build(a, M) for a in d[1:]])
    if t == "sconst":
        return getattr(M.S, d[1])
    if t == "setop":
        return getattr(M, d[1])(build(d[2], M), build(d[3], M))
    if t == "matrix":
        return M.Matrix(d[1], d[2], [build(a, M) for a in d[3]])
    if t == "poly":
        return M.Poly(build(d[1], M), *[M.Symbol(g, **SYMBOLS[g]) for g in d[2:]])
    if t in _mods.NODES:
        return _mods.build(d, M, build)
    raise ValueError(f"unknown description {t!r}")


def source(d) -> str:
    """Python source building ``d``, given the names from ``symbols_used``."""
    t = d[0]
    if t == "sym":
        return d[1]
    if t == "int":
        return f"Integer({d[1]})"
    if t == "rat":
        return f"Rational({d[1]}, {d[2]})"
    if t == "float":
        return f"Float({d[1]!r})" if d[2] is None else f"Float({d[1]!r}, {d[2]})"
    if t == "const":
        return "-oo" if d[1] == "-oo" else d[1]
    if t in ("add", "mul"):
        sep = " + " if t == "add" else "*"
        return "(" + sep.join(source(a) for a in d[1:]) + ")"
    if t == "sub":
        return f"({source(d[1])} - {source(d[2])})"
    if t == "div":
        return f"({source(d[1])}/{source(d[2])})"
    if t == "pow":
        return f"({source(d[1])})**({source(d[2])})"
    if t == "neg":
        return f"(-{source(d[1])})"
    if t == "fn":
        args = [source(a) for a in d[2:]]
        if d[1] == "polylog_2":
            return f"polylog(2, {args[0]})"
        if d[1] == "gamma_lower":
            return f"lowergamma({', '.join(args)})"
        if d[1] == "assoc_legendre_1":
            return f"assoc_legendre({args[0]}, 1, {args[1]})"
        return f"{d[1]}({', '.join(args)})"
    if t == "pw":
        return f"Piecewise(({source(d[1])}, {source(d[2])}), ({source(d[3])}, True))"
    if t == "rel":
        return f"{d[1]}({source(d[2])}, {source(d[3])})"
    if t == "bconst":
        return d[1]
    if t == "bool":
        return f"{d[1]}({', '.join(source(a) for a in d[2:])})"
    if t == "interval":
        return f"Interval({source(d[1])}, {source(d[2])}, {d[3]}, {d[4]})"
    if t == "finiteset":
        return f"FiniteSet({', '.join(source(a) for a in d[1:])})"
    if t == "sconst":
        return f"S.{d[1]}"
    if t == "setop":
        return f"{d[1]}({source(d[2])}, {source(d[3])})"
    if t == "matrix":
        return f"Matrix({d[1]}, {d[2]}, [{', '.join(source(a) for a in d[3])}])"
    if t == "poly":
        return f"Poly({source(d[1])}, {', '.join(d[2:])})"
    if t in _mods.NODES:
        return _mods.source(d, source)
    if t == "table":
        return _table.call_source(d)
    raise ValueError(f"unknown description {t!r}")


def symbols_used(*descs) -> list[str]:
    """Symbol names a description (or op argument) refers to, sorted."""
    out: set[str] = set()
    if descs and isinstance(descs[0], list) and descs[0][:1] == ["table"]:
        return []

    def walk(d):
        if isinstance(d, list):
            if d and d[0] == "sym":
                out.add(d[1])
            elif d and d[0] == "poly":
                out.update(d[2:])
            for a in d:
                walk(a)

    for d in descs:
        walk(d)
    return sorted(out)


def symbol_source(name: str) -> str:
    kw = "".join(f", {k}={v}" for k, v in SYMBOLS[name].items())
    return f'{name} = M.Symbol("{name}"{kw})'


def head(d) -> str:
    """A short name for a description's top node (for finding signatures)."""
    t = d[0]
    if t in ("fn", "rel", "bool", "setop", "const", "sconst", "table"):
        return f"{t}:{d[1]}"
    if t == "sym":
        return "sym"
    return t


# -- the newer modules' kinds (they import this module's helpers) ---------------

from just.fuzzing import _fuzz_mods as _mods
from just.fuzzing import _fuzz_mods_ops as _mods_ops
from just.fuzzing import _fuzz_table as _table

KINDS += _mods.KINDS
# The shared operation table: about half of all cases (thousands of
# operations, each picked uniformly), without starving the core kinds.
KINDS.append((120, "table"))
OPS["table"] = []
OPS.update(_mods.OPS)
for _k, _extra in _mods.CORE_OPS.items():
    OPS[_k] = OPS[_k] + _extra
