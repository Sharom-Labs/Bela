"""Differential testing against SymPy's exact forms.

A random *program* (a nested tuple, independent of library) is built once
with bela and once with SymPy. The bela result is converted to SymPy
without re-evaluating it (``exact``), and the two are compared with SymPy's
structural ``==``, which includes argument order. ``native_raw`` gives the
same structure text as ``raw(exact(e))`` without importing SymPy, for tests
that compare with stored SymPy references.
"""

from __future__ import annotations

import random

FUNCS = [
    "sin",
    "cos",
    "tan",
    "exp",
    "log",
    "Abs",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    "cot",
    "coth",
    "acot",
    "acoth",
    "sec",
    "csc",
    "sech",
    "csch",
    "asec",
    "acsc",
    "asech",
    "acsch",
    "asinh",
    "acosh",
    "atanh",
    "floor",
    "ceiling",
    "frac",
    "gamma",
    "factorial",
    "loggamma",
]

_SPECIAL_KINDS = {
    "ComplexInfinity",
    "NaN",
    "Infinity",
    "NegativeInfinity",
    "ImaginaryUnit",
    "Pi",
    "Exp1",
    "EulerGamma",
    "Catalan",
    "GoldenRatio",
    "TribonacciConstant",
}


def _sympy_order(args, lib="sympy"):
    """Arguments of an Add or Mul as SymPy stores them: sorted, `zoo` first."""
    import importlib

    zoo = importlib.import_module("sympy_bela.sympy" if lib == "sympy_bela" else lib).zoo
    args = sorted(args, key=importlib.import_module(lib + ".core.basic")._args_sortkey)
    nums = [a for a in args if a.is_Number]
    zoos = [a for a in args if a is zoo]
    return nums + zoos + [a for a in args if not a.is_Number and a is not zoo]


def exact(e):
    """Convert a bela expression to SymPy without any evaluation."""
    import sympy
    from sympy_bela._engine_tools import post_order
    from sympy_bela.sympy.core.function import AppliedUndef

    memo = {}
    for n in post_order([e]):
        a = [memo[x] for x in n.args]
        k = type(n).__name__
        if n.is_Integer:
            r = sympy.Integer(n.p)
        elif n.is_Rational:
            r = sympy.Rational(n.p, n.q)
        elif n.is_Float:
            r = (
                sympy.Float._new(n._mpf_, n._prec)
                if n._mpf_[1]
                else sympy.Float(0, precision=n._prec)
            )
        elif n.is_Dummy:
            r = sympy.Dummy(n.name, n.dummy_index, **n._assumptions_orig)
        elif n.is_Symbol:
            r = sympy.Symbol(n.name, **n._assumptions_orig)
        elif isinstance(n, AppliedUndef):
            r = sympy.Function(k, **n._head.given)(*a)
        elif k == "Derivative":
            r = sympy.Expr.__new__(sympy.Derivative, *a)
        elif k == "Subs":
            r = sympy.Subs(*a)
        elif k == "Tuple":
            r = sympy.Tuple(*a)
        elif k in _SPECIAL_KINDS:
            r = getattr(sympy.S, k)
        elif k == "Add":
            r = sympy.Add._from_args(a if n._is_ordered else _sympy_order(a))
        elif k == "Mul":
            r = sympy.Mul._from_args(a if n._is_ordered else _sympy_order(a))
        elif k == "Pow":
            r = sympy.Pow(*a, evaluate=False)
        else:
            r = getattr(sympy, k)(*a, evaluate=False)
        memo[n] = r
    return memo[e]


def raw(e) -> str:
    """The structure of a SymPy expression with arguments in stored order.

    Unlike ``srepr``, this doesn't reorder the terms of a sum.
    """
    import sympy

    if e.is_Symbol:
        return e.name
    if not e.args:
        return sympy.srepr(e)
    return type(e).__name__ + "(" + ", ".join(raw(a) for a in e.args) + ")"


def native_raw(e) -> str:
    """``raw(exact(e))`` for a bela expression ``e``, computed with bela."""
    from sympy_bela.sympy import srepr

    if e.is_Symbol:
        return e.name
    if not e.args:
        return srepr(e)
    name = type(e).__name__
    args = e.args
    if name in ("Add", "Mul") and not e._is_ordered:
        args = _sympy_order(args, "sympy_bela.sympy")
    return name + "(" + ", ".join(native_raw(a) for a in args) + ")"


COMPLEX_FUNCS = ["re", "im", "conjugate", "arg", "sign"]

# Symbols with assumptions, for the `assumptions` option.
ASSUMING = [
    ("p", (("positive", True),)),
    ("n", (("negative", True),)),
    ("r", (("real", True),)),
    ("k", (("integer", True),)),
    ("m", (("nonnegative", True),)),
    ("e", (("even", True),)),
    ("o", (("odd", True),)),
    ("q", (("rational", True), ("nonzero", True))),
    ("w", (("positive", True), ("integer", True))),
    # complex implies finite. Spelling finite out would make this the
    # interned `c` for every later test in the worker; see
    # test_given_assumptions_are_per_object.
    ("c", (("complex", True),)),
]


def program(
    rng: random.Random,
    depth: int,
    *,
    constants=False,
    floats=False,
    funcs=FUNCS,
    expand=False,
    assumptions=False,
    diff=False,
    undefined=False,
    subs=False,
    numeric=False,
    minmax=False,
):
    """A random expression as a nested tuple.

    With ``diff``, derivatives (``("diff", expr, var, n)``) appear; with
    ``undefined``, applications of the undefined functions ``f``, ``g``
    (one argument) and ``h`` (two).
    """
    if depth == 0 or rng.random() < 0.2:
        leaves = [
            ("sym", "x"),
            ("sym", "y"),
            ("sym", "z"),
            ("int", rng.choice([-3, -2, -1, 0, 1, 2, 3, 4, 6, 8, 12, 18])),
            ("rat", rng.choice([1, -2, 3, -1, 5]), rng.choice([2, 3, 4])),
        ]
        if constants:
            leaves.append(
                (
                    "const",
                    rng.choice(["I", "pi", "E", "oo", "EulerGamma", "GoldenRatio"]),
                )
            )
        if assumptions:
            for _ in range(3):
                name, a = rng.choice(ASSUMING)
                leaves.append(("sym", name, a))
        if floats and rng.random() < 0.3:
            leaves.append(("float", rng.choice([0.5, -1.5, 2.0, 0.25])))
        if numeric:
            leaves = [leaf for leaf in leaves if leaf[0] != "sym"]
        return rng.choice(leaves)
    ops = ["add", "add", "mul", "mul", "sub", "div", "pow", "rpow", "sqrt", "f"]
    if expand:
        ops.append("expand")
    if diff:
        ops += ["diff", "diff"]
    if undefined:
        ops += ["uf", "uf2"]
    if subs:
        ops += ["subs", "subs"]
    if minmax:
        ops += ["Max", "Min"]
    op = rng.choice(ops)

    def sub():
        return program(
            rng,
            depth - 1,
            constants=constants,
            floats=floats,
            funcs=funcs,
            expand=expand,
            assumptions=assumptions,
            diff=diff,
            undefined=undefined,
            subs=subs,
            numeric=numeric,
            minmax=minmax,
        )

    if op == "subs":
        e = sub()
        pieces = _subprograms(e)
        if rng.random() < 0.7 and pieces:
            old = rng.choice(pieces)
        else:
            old = program(rng, 1)
        new = program(rng, rng.choice([0, 1]))
        return ("subs", e, old, new)
    if op == "diff":
        return ("diff", sub(), rng.choice("xyz"), rng.choice([1, 1, 1, 2]))
    if op == "uf":
        return ("uf", rng.choice("fg"), sub())
    if op == "uf2":
        return ("uf2", "h", sub(), sub())
    if op in ("Max", "Min"):
        return (op, sub(), sub())
    if op == "expand":
        hint = rng.choice(
            [
                None,
                None,
                None,
                "complex",
                "complex",
                "mul",
                "multinomial",
                "power_base",
                "power_exp",
            ]
        )
        return ("expand", sub()) if hint is None else ("expand", sub(), hint)
    if op == "f":
        return (rng.choice(funcs), sub())
    if op == "sqrt":
        return ("sqrt", sub())
    if op == "pow":
        return ("pow", sub(), ("int", rng.choice([2, 3, -1, -2, 4])))
    if op == "rpow":
        return (
            "pow",
            sub(),
            ("rat", rng.choice([1, -1, 3, 2, -3]), rng.choice([2, 3])),
        )
    return (op, sub(), sub())


def _subprograms(p):
    """The sub-programs of a program that are expressions, and sums or
    products of two of a sum's or product's operands (partial matches)."""
    out = []
    if p[0] in ("sym", "int", "rat", "float", "const"):
        return [p]
    if p[0] in ("add", "sub", "mul", "div", "pow"):
        out.append(p)
        for q in p[1:]:
            if isinstance(q, tuple):
                out.extend(_subprograms(q))
        return out
    out.append(p)
    for q in p[1:]:
        if isinstance(q, tuple):
            out.extend(_subprograms(q))
    return out


def build(p, lib):
    """Evaluate a program with a library module (``sympy_bela`` or ``sympy``)."""
    t = p[0]
    if t == "sym":
        return lib.Symbol(p[1], **dict(p[2] if len(p) > 2 else ()))
    if t == "int":
        return lib.Integer(p[1])
    if t == "rat":
        return lib.Rational(p[1], p[2])
    if t == "float":
        return lib.Float(p[1])
    if t == "const":
        return getattr(lib, p[1])
    if t == "sqrt":
        return lib.sqrt(build(p[1], lib))
    if t == "expand":
        if len(p) == 3:
            return getattr(lib, "expand_" + p[2])(build(p[1], lib))
        return lib.expand(build(p[1], lib))
    if t == "subs":
        return build(p[1], lib).subs(build(p[2], lib), build(p[3], lib))
    if t == "diff":
        return lib.diff(build(p[1], lib), lib.Symbol(p[2]), p[3])
    if t == "uf":
        return lib.Function(p[1])(build(p[2], lib))
    if t == "uf2":
        return lib.Function(p[1])(build(p[2], lib), build(p[3], lib))
    if t in ("Max", "Min"):
        return getattr(lib, t)(build(p[1], lib), build(p[2], lib))
    if len(p) == 2:
        return getattr(lib, t)(build(p[1], lib))
    a, b = build(p[1], lib), build(p[2], lib)
    if t == "add":
        return a + b
    if t == "sub":
        return a - b
    if t == "mul":
        return a * b
    if t == "div":
        return a / b
    return a**b
