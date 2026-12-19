"""polylog, lerchphi, dirichlet_eta, riemann_xi and stieltjes against
SymPy: evaluation, derivatives, rewrites, expansion and evalf."""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    *[
        f"polylog({s}, {z})"
        for s in ["s", "0", "-1", "2", "3"]
        for z in ["1", "-1", "0", "z", "S.Half", "2", "I", "-I", "1 + I", "(1 - I)/2"]
    ],
    "polylog(2, -(sqrt(5) - 1)/2)",
    "polylog(2, (3 - sqrt(5))/2)",
    "polylog(s, exp_polar(I*pi*Rational(4, 3)))",
    "polylog(s, exp_polar(I*pi)/3)",
    "polylog(s, z).diff(z)",
    "polylog(s, z).rewrite(lerchphi)",
    *[f"expand_func(polylog({s}, z))" for s in [1, 0, -1, -2, -5, 2]],
    "polylog(s, 0, evaluate=False).is_zero",
    "polylog(3, x).series(x, 0, 5)",
    "lerchphi(z, s, a).diff(z)",
    "lerchphi(z, s, a).diff(a)",
    *[
        f"expand_func(lerchphi({z}, {s}, {a}))"
        for z, s, a in [
            ("1", "s", "a"),
            ("z", "-1", "a"),
            ("z", "-2", "a"),
            ("z", "s", "1"),
            ("z", "s", "S(3)/2"),
            ("z", "s", "-S(1)/2"),
            ("-1", "s", "a"),
            ("I", "s", "a"),
            ("-I", "s", "a"),
            ("exp(2*I*pi/3)", "s", "a"),
            ("z", "s", "S(1)/3"),
        ]
    ],
    "lerchphi(-1, s, a).rewrite(zeta)",
    "lerchphi(z, s, 1).rewrite(polylog)",
    "zeta(s).rewrite(lerchphi)",
    # zeta(s, 2) is zeta(s) - 1 for any integer s
    "zeta(2**64 + 1, 2)",
    "series(zeta(2**64 + 1, 2), x, oo, 3)",
    "zeta(s, a).rewrite(lerchphi)",
    "zeta(s).rewrite(dirichlet_eta)",
    "zeta(-n).rewrite(bernoulli)",
    "zeta(4).rewrite(bernoulli)",
    *[f"dirichlet_eta({s})" for s in ["0", "1", "2", "-1", "x", "-2"]],
    "dirichlet_eta(x, 1)",
    "dirichlet_eta(1, a)",
    "dirichlet_eta(2, 3)",
    "dirichlet_eta(x).rewrite(zeta)",
    "dirichlet_eta(x, a).rewrite(zeta)",
    "dirichlet_eta(x).rewrite(genocchi)",
    "dirichlet_eta(I).evalf(10)",
    "dirichlet_eta(3).evalf(30)",
    *[f"riemann_xi({s})" for s in ["0", "1", "2", "3", "-1", "x"]],
    "riemann_xi(x).rewrite(zeta)",
    *[f"stieltjes({n})" for n in ["0", "-1", "nan", "S.Half", "n", "k"]],
    "stieltjes(0, 1)",
    "stieltjes(x, -1)",
    "stieltjes(x, nan)",
    "stieltjes(1).evalf()",
    "stieltjes(2, 3).evalf(20)",
    "andre(x).rewrite(polylog)",
    "genocchi(n, x).rewrite(dirichlet_eta)",
]


# Exact results that SymPy's own (guarded) tests assert:
# sympy/functions/special/tests/test_zeta_functions.py::test_polylog_expansion,
# test_polylog_values, test_derivatives, test_lerchphi_expansion,
# test_rewriting, test_dirichlet_eta_eval, test_riemann_xi_eval and
# test_stieltjes.
COVERED_UPSTREAM = {
    "polylog(s, 1)",
    "polylog(s, -1)",
    "polylog(s, 0)",
    "polylog(2, 2)",
    "polylog(2, S.Half)",
    "polylog(s, exp_polar(I*pi*Rational(4, 3)))",
    "polylog(s, exp_polar(I*pi)/3)",
    "polylog(s, z).diff(z)",
    "polylog(s, z).rewrite(lerchphi)",
    "expand_func(polylog(1, z))",
    "expand_func(polylog(0, z))",
    "expand_func(polylog(-1, z))",
    "lerchphi(z, s, a).diff(z)",
    "lerchphi(z, s, a).diff(a)",
    "expand_func(lerchphi(1, s, a))",
    "expand_func(lerchphi(z, -1, a))",
    "expand_func(lerchphi(z, s, 1))",
    "expand_func(lerchphi(-1, s, a))",
    "lerchphi(z, s, 1).rewrite(polylog)",
    "zeta(s, a).rewrite(lerchphi)",
    "zeta(s).rewrite(dirichlet_eta)",
    "dirichlet_eta(0)",
    "dirichlet_eta(1)",
    "dirichlet_eta(2)",
    "dirichlet_eta(-1)",
    "dirichlet_eta(I).evalf(10)",
    "riemann_xi(0)",
    "riemann_xi(1)",
    "riemann_xi(2)",
    "stieltjes(0)",
    "stieltjes(-1)",
    "stieltjes(nan)",
    "stieltjes(0, 1)",
}
CASES = [c for c in CASES if c not in COVERED_UPSTREAM]


def _numeric_cases():
    rng = random.Random(3)
    out = []
    for _ in range(40):
        s = rng.choice([2, 3, Ellipsis, -1])
        s = "Rational(5, 2)" if s is Ellipsis else s
        z = f"Rational({rng.randint(-9, 9)}, 10)"
        out.append(f"polylog({s}, {z}).evalf({rng.choice([15, 30])})")
    for _ in range(15):
        z = f"Rational({rng.randint(-9, 9)}, 10)"
        out.append(
            f"lerchphi({z}, {rng.choice([2, 3])}, Rational({rng.randint(1, 9)}, 4)).evalf()"
        )
    return out


CASES += _numeric_cases()


def run(M, c):
    ns = public(M)
    for v in "asxz":
        ns[v] = M.Symbol(v)
    ns.update(
        n=M.Symbol("n", integer=True, positive=True), k=M.Symbol("k", noninteger=True)
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, (bool, type(None), str)):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
