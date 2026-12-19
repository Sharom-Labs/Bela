"""Differential fuzzer, part 8: operations on the newer modules' kinds.

``apply(case, e, M)`` evaluates a case whose operation is listed in
``_fuzz_mods.OPS`` (or ``CORE_OPS``) on the built object ``e``;
``op_source(case)`` is the same call as Python source (``E`` the object) for
regression tests; ``op_arg(rng, op, desc)`` draws an operation's argument.
Non-Basic results (holonomic functions, numeric arrays) are rendered with
``str``/``repr`` here, so ``_fuzz_ops.text`` compares them exactly.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from just.fuzzing._fuzz_gen import build, poly
from just.fuzzing._fuzz_mods import holo_expr, sub

MOD_OPS = {
    "q_qapply", "q_dagger", "q_doit", "q_expand_comm", "q_tp_simp", "q_tp_expand",
    "q_represent", "q_rewrite", "q_measure",
    "holo_str", "holo_to_expr", "holo_series", "holo_add", "holo_mul", "holo_diff",
    "holo_integrate", "holo_sequence",
    "laplace", "laplace_nc", "inverse_laplace", "mellin", "fourier",
    "inverse_fourier", "sine_transform", "cosine_transform",
    "intpoly", "intpoly_list",
    "st_density", "st_cdf", "st_E", "st_variance", "st_P", "st_moment", "st_sample",
    "st_E_expr",
    "plot_points",
    "sq_wicks", "sq_wicks_full", "sq_evaluate_deltas", "sq_doit",
    "beam_reactions", "beam_shear", "beam_moment", "beam_slope", "beam_deflection",
    "beam_load",
    "parse", "parse_str",
    "adjugate", "nullspace", "columnspace", "eigenvects", "LUdecomposition",
    "echelon_form", "trace", "cofactor_matrix", "jordan_form", "QRdecomposition",
    "is_diagonalizable", "diagonalize", "cholesky", "matrix_exp", "singular_values",
    "rowspace",
    "poly_tuple", "poly_eval", "poly_compose", "poly_as_expr", "poly_eq_expr",
    "poly_matrix", "poly_integrate",
}  # fmt: skip

MODULE = {
    "q_": "physics.quantum", "holo_": "holonomic", "laplace": "integrals",
    "inverse_": "integrals", "mellin": "integrals", "fourier": "integrals",
    "sine_": "integrals", "cosine_": "integrals", "intpoly": "integrals",
    "st_": "stats", "plot_": "plotting", "sq_": "physics.secondquant",
    "beam_": "physics.continuum_mechanics", "parse": "parsing", "poly_": "polys",
}  # fmt: skip


def module_of(op: str) -> str:
    for prefix, mod in MODULE.items():
        if op.startswith(prefix):
            return mod
    return "matrices" if op in MOD_OPS else "core"


def op_arg(rng, op, desc):
    if op == "holo_series":
        return rng.choice([3, 4, 6])
    if op in ("holo_add", "holo_mul"):
        return holo_expr(rng, 1)
    if op == "st_P":
        return rng.choice([0, 1, 2, -1])
    if op == "st_moment":
        return rng.choice([1, 2, 3])
    if op == "st_sample":
        return rng.choice([0, 1, 42])
    if op == "poly_eval":
        return rng.choice([0, 1, 2, -3])
    if op == "poly_compose":
        return poly(rng, 1)
    return None


def _np(v):
    """Numeric results (numpy scalars and arrays) as plain Python values."""
    if hasattr(v, "tolist"):
        return v.tolist()
    if isinstance(v, (list, tuple)):
        return [_np(a) for a in v]
    return v


def _floats(v):
    """Exact float text (repr round-trips), recursively."""
    if isinstance(v, list):
        return [_floats(a) for a in v]
    if isinstance(v, (float, complex)):
        return repr(v)
    return v


def _parse(text, style, M):
    if style in ("expr", "implicit", "noeval"):
        p = sub(M, "parsing.sympy_parser")
        if style == "noeval":
            return p.parse_expr(text, evaluate=False)
        if style == "implicit":
            tr = p.standard_transformations + (p.implicit_multiplication_application,)
            return p.parse_expr(text, transformations=tr)
        return p.parse_expr(text)
    if style == "latex":
        return sub(M, "parsing.latex").parse_latex(text, backend="lark")
    return sub(M, "parsing.mathematica").parse_mathematica(text)


def apply(c, e, M):
    op, arg, desc = c["op"], c["arg"], c["desc"]
    x, t, s, k = (M.Symbol(n) for n in ("x", "t", "s", "k"))
    if op.startswith("q_"):
        q = sub(M, "physics.quantum")
        if op == "q_qapply":
            return q.qapply(e)
        if op == "q_dagger":
            return q.Dagger(e)
        if op == "q_doit":
            return e.doit()
        if op == "q_expand_comm":
            return e.expand(commutator=True)
        if op == "q_tp_simp":
            return q.tensor_product_simp(e)
        if op == "q_tp_expand":
            return e.expand(tensorproduct=True)
        if op == "q_represent":
            if desc[0] == "qcirc":
                return q.represent(e, nqubits=desc[1])
            if desc[0] in ("qspin", "jket"):
                return q.represent(e, basis=sub(M, "physics.quantum.spin").Jz)
            return q.represent(e)
        if op == "q_rewrite":
            return e.rewrite("Jz")
        if op == "q_measure":
            if desc[0] == "qcirc":
                return sub(M, "physics.quantum.qubit").measure_all(q.qapply(e))
            return q.qapply(e.doit())
    if op.startswith("holo_"):
        if op == "holo_str":
            return str(e)
        if op == "holo_to_expr":
            return e.to_expr()
        if op == "holo_series":
            return e.series(n=arg)
        if op in ("holo_add", "holo_mul"):
            h2 = sub(M, "holonomic").expr_to_holonomic(build(arg, M), x)
            return str(e + h2 if op == "holo_add" else e * h2)
        if op == "holo_diff":
            return str(e.diff())
        if op == "holo_integrate":
            return str(e.integrate(x))
        if op == "holo_sequence":
            return str(e.to_sequence())
    if op == "laplace":
        return M.laplace_transform(e, t, s)
    if op == "laplace_nc":
        return M.laplace_transform(e, t, s, noconds=True)
    if op == "inverse_laplace":
        return M.inverse_laplace_transform(e, s, t)
    if op == "mellin":
        return M.mellin_transform(e, t, s)
    if op == "fourier":
        return M.fourier_transform(e, t, k)
    if op == "inverse_fourier":
        return M.inverse_fourier_transform(e, t, k)
    if op == "sine_transform":
        return M.sine_transform(e, t, k)
    if op == "cosine_transform":
        return M.cosine_transform(e, t, k)
    if op == "intpoly":
        return sub(M, "integrals.intpoly").polytope_integrate(e[0], e[1])
    if op == "intpoly_list":
        y = M.Symbol("y")
        return sub(M, "integrals.intpoly").polytope_integrate(
            e[0], [e[1], M.Integer(1), x * y]
        )
    if op.startswith("st_"):
        st = sub(M, "stats")
        if op == "st_density":
            return st.density(e)(M.Symbol("z"))
        if op == "st_cdf":
            return st.cdf(e)(M.Symbol("z"))
        if op == "st_E":
            return st.E(e)
        if op == "st_variance":
            return st.variance(e)
        if op == "st_P":
            return st.P(M.Gt(e, arg))
        if op == "st_moment":
            return st.moment(e, arg)
        if op == "st_sample":
            return _floats(_np(st.sample(e, seed=arg)))
        if op == "st_E_expr":
            return st.E(e**2 + 2 * e)
    if op == "plot_points":
        return _floats(_np(list(e.get_points())))
    if op.startswith("sq_"):
        sq = sub(M, "physics.secondquant")
        if op == "sq_wicks":
            return sq.wicks(e)
        if op == "sq_wicks_full":
            return sq.wicks(e, keep_only_fully_contracted=True)
        if op == "sq_evaluate_deltas":
            return sq.evaluate_deltas(sq.wicks(e))
        if op == "sq_doit":
            return e.doit()
    if op.startswith("beam_"):
        return {
            "beam_reactions": lambda: e.reaction_loads,
            "beam_shear": e.shear_force,
            "beam_moment": e.bending_moment,
            "beam_slope": e.slope,
            "beam_deflection": e.deflection,
            "beam_load": lambda: e.load,
        }[op]()
    if op in ("parse", "parse_str"):
        v = _parse(e, desc[1], M)
        return str(v) if op == "parse_str" else v
    # matrices
    if op == "matrix_exp":
        return e.exp()
    if op in ("adjugate", "nullspace", "columnspace", "eigenvects", "LUdecomposition",
              "echelon_form", "trace", "cofactor_matrix", "jordan_form",
              "QRdecomposition", "is_diagonalizable", "diagonalize", "cholesky",
              "singular_values", "rowspace"):  # fmt: skip
        return getattr(e, op)()
    # polys as Basic
    if op == "poly_tuple":
        return M.Tuple(e, x)
    if op == "poly_eval":
        return e.eval(arg)
    if op == "poly_compose":
        return e.compose(build(arg, M))
    if op == "poly_as_expr":
        return e.as_expr()
    if op == "poly_eq_expr":
        return [e == e.as_expr(), e.as_expr() == e]
    if op == "poly_matrix":
        return M.Matrix([[e, x]])
    if op == "poly_integrate":
        return e.integrate()
    raise ValueError(f"unknown operation {op!r}")


def op_source(c) -> str:
    """Python source for the case's operation, with E the built object."""
    op, arg, desc = c["op"], c["arg"], c["desc"]
    from just.fuzzing._fuzz_gen import source

    simple = {
        "q_qapply": "qapply(E)", "q_dagger": "Dagger(E)", "q_doit": "E.doit()",
        "q_expand_comm": "E.expand(commutator=True)",
        "q_tp_simp": "tensor_product_simp(E)", "q_tp_expand": "E.expand(tensorproduct=True)",
        "q_rewrite": "E.rewrite('Jz')",
        "holo_str": "str(E)", "holo_to_expr": "E.to_expr()", "holo_diff": "str(E.diff())",
        "holo_integrate": "str(E.integrate(x))", "holo_sequence": "str(E.to_sequence())",
        "laplace": "laplace_transform(E, t, s)",
        "laplace_nc": "laplace_transform(E, t, s, noconds=True)",
        "inverse_laplace": "inverse_laplace_transform(E, s, t)",
        "mellin": "mellin_transform(E, t, s)", "fourier": "fourier_transform(E, t, k)",
        "inverse_fourier": "inverse_fourier_transform(E, t, k)",
        "sine_transform": "sine_transform(E, t, k)",
        "cosine_transform": "cosine_transform(E, t, k)",
        "intpoly": "polytope_integrate(E[0], E[1])",
        "intpoly_list": "polytope_integrate(E[0], [E[1], 1, x*y])",
        "st_density": "density(E)(z)", "st_cdf": "cdf(E)(z)", "st_E": "E(E)",
        "st_variance": "variance(E)", "st_E_expr": "E(E**2 + 2*E)",
        "plot_points": "[a.tolist() for a in E.get_points()]",
        "sq_wicks": "wicks(E)", "sq_wicks_full": "wicks(E, keep_only_fully_contracted=True)",
        "sq_evaluate_deltas": "evaluate_deltas(wicks(E))", "sq_doit": "E.doit()",
        "beam_reactions": "E.reaction_loads", "beam_shear": "E.shear_force()",
        "beam_moment": "E.bending_moment()", "beam_slope": "E.slope()",
        "beam_deflection": "E.deflection()", "beam_load": "E.load",
        "matrix_exp": "E.exp()", "poly_tuple": "Tuple(E, x)", "poly_as_expr": "E.as_expr()",
        "poly_eq_expr": "(E == E.as_expr(), E.as_expr() == E)",
        "poly_matrix": "Matrix([[E, x]])", "poly_integrate": "E.integrate()",
    }  # fmt: skip
    if op in simple:
        return simple[op]
    if op == "q_represent":
        if desc[0] == "qcirc":
            return f"represent(E, nqubits={desc[1]})"
        if desc[0] in ("qspin", "jket"):
            return "represent(E, basis=Jz)"
        return "represent(E)"
    if op == "q_measure":
        return "measure_all(qapply(E))" if desc[0] == "qcirc" else "qapply(E.doit())"
    if op == "holo_series":
        return f"E.series(n={arg})"
    if op in ("holo_add", "holo_mul"):
        sym = "+" if op == "holo_add" else "*"
        return f"str(E {sym} expr_to_holonomic({source(arg)}, x))"
    if op == "st_P":
        return f"P(E > {arg})"
    if op == "st_moment":
        return f"moment(E, {arg})"
    if op == "st_sample":
        return f"sample(E, seed={arg})"
    if op in ("parse", "parse_str"):
        call = {
            "expr": "parse_expr(E)", "noeval": "parse_expr(E, evaluate=False)",
            "implicit": "parse_expr(E, transformations=standard_transformations"
            " + (implicit_multiplication_application,))",
            "latex": "parse_latex(E, backend='lark')", "mathematica": "parse_mathematica(E)",
        }[desc[1]]  # fmt: skip
        return f"str({call})" if op == "parse_str" else call
    if op == "poly_eval":
        return f"E.eval({arg})"
    if op == "poly_compose":
        return f"E.compose({source(arg)})"
    return f"E.{op}()"
