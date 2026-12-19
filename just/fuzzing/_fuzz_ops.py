"""Differential fuzzer, part 2: operations and their comparable outcomes.

``outcome(case, M)`` builds the case's description with library ``M``, applies
its operation and returns ``["ok", text]`` or ``["err", exception type name]``.
The text is ``srepr`` for SymPy objects (printing operations return their
string), with containers rendered recursively. The only normalizations are
the allowlisted ones in ``_fuzz_allow``.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import importlib
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from just.fuzzing._fuzz_allow import normalize
from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_mods_ops import MOD_OPS
from just.fuzzing._fuzz_mods_ops import apply as apply_mod

ASSUMPTIONS = [
    "is_zero", "is_nonzero", "is_positive", "is_negative", "is_nonnegative",
    "is_nonpositive", "is_extended_real", "is_real", "is_imaginary",
    "is_complex", "is_finite", "is_infinite", "is_integer", "is_rational",
    "is_irrational", "is_algebraic", "is_transcendental", "is_even", "is_odd",
    "is_prime", "is_composite", "is_commutative", "is_number", "is_polynomial_x",
    "is_extended_positive", "is_extended_negative",
]  # fmt: skip


def _sym(M, name):
    from just.fuzzing._fuzz_gen import SYMBOLS

    return M.Symbol(name, **SYMBOLS[name])


def _point(M, text):
    return {"0": M.Integer(0), "1": M.Integer(1), "oo": M.oo, "-oo": -M.oo}[text]


def _assumptions(e, M):
    out = []
    for name in ASSUMPTIONS:
        if name == "is_polynomial_x":
            out.append(e.is_polynomial(M.Symbol("x")))
        else:
            out.append(getattr(e, name))
    return out


def apply(op, e, arg, M):
    """The value of operation ``op`` on object ``e`` (built with ``M``)."""
    x = M.Symbol("x")
    if op == "srepr":
        return M.srepr(e)
    if op == "str":
        return str(e)
    if op == "args":
        return [e.func.__name__, [M.srepr(a) for a in e.args]]
    if op == "CoordinateSymbol.chart_identity":
        dg = importlib.import_module(f"{M.__name__}.diffgeom.diffgeom")
        patch = dg.Patch("cache_patch", dg.Manifold("cache_manifold", 2))
        coords = M.symbols("cache_x cache_y", real=True)
        first_chart = dg.CoordSystem("cache_A", patch, coords)
        second_chart = dg.CoordSystem("cache_B", patch, coords)
        index = int(e) % len(coords)
        first = dg.CoordinateSymbol(first_chart, index, real=True)
        second = dg.CoordinateSymbol(second_chart, index, real=True)
        return [
            first is second,
            first.coord_sys is first_chart,
            second.coord_sys is second_chart,
        ]
    if op == "assumptions":
        if arg == "held-zero-product":
            product = M.Mul(M.S.Zero, e, evaluate=False)
            return [product.is_rational, product.is_zero, product.is_even]
        if arg == "coth-asin-warmed":
            if e.func != M.asin or e.args[0].func != M.coth:
                raise ValueError("not the coth/asin assumptions witness")
            facts = [
                "algebraic",
                "antihermitian",
                "complex",
                "composite",
                "even",
                "extended_negative",
                "extended_nonnegative",
                "extended_nonpositive",
                "extended_nonzero",
                "extended_positive",
                "extended_real",
                "finite",
                "hermitian",
                "imaginary",
                "infinite",
                "integer",
                "irrational",
                "negative",
                "noninteger",
                "nonnegative",
                "nonpositive",
                "nonzero",
                "odd",
                "polar",
                "positive",
                "prime",
                "rational",
                "real",
                "zero",
            ]
            for term in (e.args[0], e):
                for fact in facts:
                    getattr(term, "is_" + fact)
            return e.is_extended_real
        return (
            getattr(e, arg)
            if arg in ASSUMPTIONS and arg != "is_polynomial_x"
            else _assumptions(e, M)
        )
    if op == "eq_rebuild":
        f = e.func(*e.args) if e.args else e
        return [e == f, f == e, e != f]
    if op == "free_symbols":
        return e.free_symbols
    if op in ("subs", "xreplace"):
        old, new = build(arg[0], M), build(arg[1], M)
        return e.subs(old, new) if op == "subs" else e.xreplace({old: new})
    if op == "diff":
        return M.diff(e, _sym(M, arg))
    if op == "integrate":
        return M.integrate(e, x)
    if op == "series":
        return M.series(e, x, _point(M, arg[0]), arg[1])
    if op == "nseries":
        return e.nseries(x, 0, 3)
    if op == "limit":
        return M.limit(e, x, _point(M, arg[0]), arg[1] if arg[0] in "01" else "+")
    if op == "solve":
        return M.solve(e, x)
    if op == "solveset":
        return M.solveset(e, x)
    if op == "evalf":
        return e.evalf(arg)
    if op == "N":
        return M.N(e, arg)
    if op == "latex":
        return M.latex(e)
    if op == "pretty_unicode":
        return M.pretty(e, use_unicode=True)
    if op == "pretty_ascii":
        return M.pretty(e, use_unicode=False)
    if op == "as_real_imag":
        return e.as_real_imag()
    if op in (
        "expand", "simplify", "factor", "cancel", "together", "trigsimp",
        "powsimp", "radsimp", "simplify_logic", "to_cnf",
    ):  # fmt: skip
        return getattr(M, op)(e)
    if op == "apart":
        return M.apart(e, x)
    if op == "collect":
        return M.collect(M.expand(e), x)
    # sets
    if op == "contains":
        return e.contains(build(arg, M))
    if op == "set_union":
        return e.union(build(arg, M))
    if op == "set_intersect":
        return e.intersect(build(arg, M))
    if op == "set_complement":
        return M.Complement(e, build(arg, M))
    if op == "set_measure":
        return e.measure
    if op == "set_inf_sup":
        return [e.inf, e.sup]
    if op == "set_boundary":
        return e.boundary
    # matrices
    if op == "det":
        return e.det()
    if op == "inv":
        return e.inv()
    if op == "rref":
        return e.rref()
    if op == "eigenvals":
        return e.eigenvals()
    if op == "charpoly":
        return e.charpoly(M.Symbol("lamda")).as_expr()
    if op == "rank":
        return e.rank()
    if op == "transpose_mul":
        return e.T * e
    if op == "matrix_pow":
        return e**arg
    # polys
    if op == "poly_div":
        return list(M.div(e, build(arg, M)))
    if op == "poly_gcd":
        return M.gcd(e, build(arg, M))
    if op == "factor_list":
        return e.factor_list()
    if op == "roots":
        return M.roots(e)
    if op == "all_coeffs":
        return e.all_coeffs() if len(e.gens) == 1 else e.coeffs()
    if op == "degree":
        return e.degree()
    if op == "poly_diff":
        return e.diff(x)
    if op == "sqf_list":
        return e.sqf_list()
    raise ValueError(f"unknown operation {op!r}")


def text(v, M) -> str:
    """A comparable rendering of an operation's value."""
    if isinstance(v, str):
        return repr(v)
    if isinstance(v, (bool, int, float, type(None))):
        return repr(v)
    if isinstance(v, dict):
        items = sorted(f"{text(k, M)}: {text(w, M)}" for k, w in v.items())
        return "{" + ", ".join(items) + "}"
    if isinstance(v, (set, frozenset)):
        return "set{" + ", ".join(sorted(text(a, M) for a in v)) + "}"
    if isinstance(v, (list, tuple)):
        o, c = ("[", "]") if isinstance(v, list) else ("(", ")")
        return o + ", ".join(text(a, M) for a in v) + c
    try:
        return M.srepr(v)
    except Exception:  # noqa: BLE001 - fall back to the type for unknown values
        return f"<{type(v).__name__}>"


def affine_piecewise_substitution(c):
    """Return exact integer branch data for the raw affine-endpoint witness."""
    if c["kind"] != "expr" or c["op"] != "subs":
        return None
    match c["desc"], c["arg"]:
        case (
            [
                "pw",
                ["int", a],
                ["rel", "Eq", ["sym", "x"], ["sub", ["sym", "x"], ["int", k]]],
                ["int", b],
            ],
            [["sym", "x"], ["const", "oo" | "-oo"]],
        ) if all(type(n) is int for n in (a, b, k)):
            return a, b
    return None


def outcome(c: dict, M, *, observe=None) -> list:
    """``["ok", text]`` or ``["err", type name]`` for case ``c`` under ``M``."""
    if c["kind"] in ("table", "table-c"):
        from just.fuzzing._fuzz_table_run import outcome as table_outcome

        return table_outcome(c, M, observe=observe)
    try:
        if c["op"] == "str" and c["arg"] == "evaluate-false":
            with M.evaluate(False):
                return ["ok", normalize(text(str(build(c["desc"], M)), M))]
        e = build(c["desc"], M)
        if c["op"] in MOD_OPS:
            v = apply_mod(c, e, M)
        else:
            v = apply(c["op"], e, c["arg"], M)
        if observe is not None:
            op = c["op"]
            args = [e, M.Symbol("x")] if op in ("integrate", "solve") else [e]
            if op == "diff":
                args = [e, _sym(M, c["arg"])]
            elif op == "solveset":
                args = [e, M.Symbol("x")]
            elif op in ("set_union", "set_intersect", "set_complement"):
                args = [e, build(c["arg"], M)]
            elif op in ("limit", "series"):
                a, b = c["arg"]
                args = [
                    e,
                    M.Symbol("x"),
                    _point(M, a),
                    b if op == "series" or a in "01" else "+",
                ]
            if op == "QRdecomposition":
                op = "MatrixBase.QRdecomposition"
            options = {"fact": c["arg"]} if op == "assumptions" and c["arg"] else {}
            if (branches := affine_piecewise_substitution(c)) is not None:
                op = "subs.affine_piecewise_endpoint"
                args = list(branches)
            observe("python", op, args, options, v)
        return ["ok", normalize(text(v, M))]
    except (KeyboardInterrupt, SystemExit):
        raise
    except BaseException as exc:
        if type(exc).__name__ == "FuzzTimeout":
            raise
        return ["err", type(exc).__name__]
