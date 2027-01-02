"""The elliptic integrals against SymPy: evaluation, assumptions,
derivatives, conjugates, rewrites, series, printing and evalf."""

import json
import random
import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

VALUES = [
    "0",
    "1",
    "-1",
    "Rational(1, 2)",
    "2",
    "oo",
    "-oo",
    "I*oo",
    "-I*oo",
    "zoo",
    "x",
    "-x",
]
ANGLES = ["0", "pi/2", "pi", "-pi", "3*pi/2", "z", "-z", "pi/3"]

CASES = [
    # special values
    *[f"elliptic_k({m})" for m in VALUES],
    *[f"elliptic_e({m})" for m in VALUES],
    *[f"elliptic_f({z}, {m})" for z in ANGLES for m in ["0", "x", "oo", "-oo", "1"]],
    *[f"elliptic_e({z}, {m})" for z in ANGLES for m in ["0", "x", "oo", "-oo", "1"]],
    *[
        f"elliptic_pi({n}, {m})"
        for n in ["0", "1", "x", "oo", "-oo", "2"]
        for m in ["0", "1", "x", "oo", "y"]
    ],
    *[
        f"elliptic_pi({n}, {z}, {m})"
        for n in ["0", "1", "x", "oo", "2"]
        for z in ["z", "-z", "pi/2", "pi"]
        for m in ["0", "x", "oo", "y"]
    ],
    # assumptions
    *[f"elliptic_k({m}).is_zero" for m in ["oo", "x", "p"]],
    *[f"elliptic_f({z}, {m}).is_zero" for z in ["0", "z"] for m in ["oo", "x"]],
    # derivatives
    "elliptic_k(x).diff(x)",
    "elliptic_k(x**2).diff(x)",
    "elliptic_f(z, x).diff(z)",
    "elliptic_f(z, x).diff(x)",
    "elliptic_e(x).diff(x)",
    "elliptic_e(z, x).diff(z)",
    "elliptic_e(z, x).diff(x)",
    "elliptic_pi(y, x).diff(y)",
    "elliptic_pi(y, x).diff(x)",
    "elliptic_pi(y, z, x).diff(y)",
    "elliptic_pi(y, z, x).diff(z)",
    "elliptic_pi(y, z, x).diff(x)",
    # conjugates
    *[
        f"conjugate(elliptic_k({m}))"
        for m in ["x", "r", "-p", "p + 1", "Rational(1, 2)", "3"]
    ],
    *[f"conjugate(elliptic_f(z, {m}))" for m in ["x", "-p", "3"]],
    *[f"conjugate(elliptic_e({m}))" for m in ["x", "-p", "3"]],
    *[f"conjugate(elliptic_e(z, {m}))" for m in ["x", "-p", "3"]],
    *[f"conjugate(elliptic_pi({n}, {m}))" for n in ["x", "3"] for m in ["y", "3"]],
    *[
        f"conjugate(elliptic_pi({n}, z, {m}))"
        for n in ["x", "-p", "3"]
        for m in ["y", "-p", "3"]
    ],
    # rewrites
    *[f"elliptic_k(x).rewrite({t!r})" for t in ["hyper", "meijerg"]],
    *[f"elliptic_e(x).rewrite({t!r})" for t in ["hyper", "meijerg"]],
    *[f"elliptic_e(z, x).rewrite({t!r})" for t in ["hyper", "meijerg"]],
    # (str: the integration variable is a new Dummy)
    *[
        f"str({e}.rewrite('Integral'))"
        for e in [
            "elliptic_k(x)",
            "elliptic_e(x)",
            "elliptic_e(z, x)",
            "elliptic_f(z, x)",
            "elliptic_pi(y, x)",
            "elliptic_pi(y, z, x)",
        ]
    ],
    # series
    "elliptic_k(x).series(x, n=4)",
    "elliptic_e(x).series(x, n=4)",
    "elliptic_k(x**2 + x).series(x, n=3)",
    "elliptic_e(z, x).series(x, n=3)",
]


# Exact results that SymPy's own (guarded) tests assert:
# sympy/functions/special/tests/test_elliptic_integrals.py::test_K, test_F,
# test_E and test_P.
COVERED_UPSTREAM = {
    "elliptic_k(0)",
    "elliptic_k(1)",
    "elliptic_k(-1)",
    "elliptic_k(Rational(1, 2))",
    "elliptic_k(oo)",
    "elliptic_k(-oo)",
    "elliptic_k(I*oo)",
    "elliptic_k(-I*oo)",
    "elliptic_k(zoo)",
    "elliptic_e(0)",
    "elliptic_e(1)",
    "elliptic_e(oo)",
    "elliptic_e(-oo)",
    "elliptic_e(zoo)",
    "elliptic_f(z, 0)",
    "elliptic_f(0, x)",
    "elliptic_f(z, oo)",
    "elliptic_f(z, -oo)",
    "elliptic_f(-z, x)",
    "elliptic_e(z, 0)",
    "elliptic_e(0, x)",
    "elliptic_e(z, oo)",
    "elliptic_e(z, -oo)",
    "elliptic_e(-z, x)",
    "elliptic_pi(0, x)",
    "elliptic_pi(1, x)",
    "elliptic_pi(x, 0)",
    "elliptic_pi(2, 1)",
    "elliptic_pi(x, x)",
    "elliptic_pi(0, z, x)",
    "elliptic_pi(1, z, x)",
    "elliptic_pi(oo, z, x)",
    "elliptic_pi(x, z, 0)",
    "elliptic_pi(x, z, oo)",
    "elliptic_pi(x, -z, y)",
    "elliptic_k(x).diff(x)",
    "elliptic_f(z, x).diff(z)",
    "elliptic_f(z, x).diff(x)",
    "elliptic_e(x).diff(x)",
    "elliptic_e(z, x).diff(z)",
    "elliptic_e(z, x).diff(x)",
    "elliptic_pi(y, x).diff(y)",
    "elliptic_pi(y, x).diff(x)",
    "elliptic_pi(y, z, x).diff(y)",
    "elliptic_pi(y, z, x).diff(z)",
    "elliptic_pi(y, z, x).diff(x)",
    "elliptic_k(x).rewrite('hyper')",
    "elliptic_k(x).rewrite('meijerg')",
    "elliptic_e(x).rewrite('hyper')",
    "elliptic_e(x).rewrite('meijerg')",
    "str(elliptic_k(x).rewrite('Integral'))",
    "str(elliptic_e(x).rewrite('Integral'))",
    "str(elliptic_e(z, x).rewrite('Integral'))",
    "str(elliptic_f(z, x).rewrite('Integral'))",
    "str(elliptic_pi(y, x).rewrite('Integral'))",
    "str(elliptic_pi(y, z, x).rewrite('Integral'))",
}
# The closed forms hold only before the first pole on the way to z: see
# test_a_circular_integral_past_a_pole.
WRONG_PAST_A_POLE = {
    "elliptic_pi(1, z, 0)",
    "elliptic_pi(1, -z, 0)",
    "elliptic_pi(1, pi, 0)",
    "elliptic_pi(x, -z, 0)",
    "elliptic_pi(2, z, 0)",
    "elliptic_pi(2, -z, 0)",
}
CASES = [c for c in CASES if c not in COVERED_UPSTREAM | WRONG_PAST_A_POLE]


def _numeric_cases():
    """evalf at seeded random real and complex arguments."""
    rng = random.Random(5)

    def rat():
        return f"Rational({rng.randint(-30, 30)}, {rng.choice([1, 2, 3, 5, 7, 10])})"

    def below_one():
        # elliptic_pi's characteristic and parameter where mpmath's R_J
        # needs no numerical integration (which isn't ported)
        return f"Rational({rng.randint(-30, 9)}, 10)"

    def arg():
        r = rng.random()
        if r < 0.5:
            return rat()
        if r < 0.75:
            return f"{rat()} + {rat()}*I"
        return f"Float({rng.uniform(-5, 5)!r}, 30)"

    out = []
    for _ in range(100):
        n = rng.choice([15, 30, 50])
        f = rng.choice(["k", "f", "e1", "e2", "pi2", "pi3"])
        if f == "k":
            out.append(f"elliptic_k({arg()}).evalf({n})")
        elif f == "f":
            out.append(f"elliptic_f({arg()}, {arg()}).evalf({n})")
        elif f == "e1":
            out.append(f"elliptic_e({arg()}).evalf({n})")
        elif f == "e2":
            out.append(f"elliptic_e({arg()}, {arg()}).evalf({n})")
        elif f == "pi2":
            out.append(f"elliptic_pi({below_one()}, {below_one()}).evalf({n})")
        else:
            out.append(
                f"elliptic_pi({below_one()}, {rat()}/7, {below_one()}).evalf({n})"
            )
    return out


CASES += _numeric_cases()

for _e in [
    "elliptic_k(x)",
    "elliptic_f(z, x)",
    "elliptic_e(x)",
    "elliptic_e(z, x)",
    "elliptic_pi(y, x)",
    "elliptic_pi(y, z, x)",
]:
    CASES += [
        f"latex({_e})",
        f"latex({_e}**2)",
        f"pretty({_e})",
        f"upretty({_e})",
        f"str({_e})",
        f"srepr({_e})",
        f"pycode({_e})",
        f"mathematica_code({_e})",
    ]


def run(M, c):
    ns = public(M)
    ns.update(
        upretty=lambda e: M.pretty(e, use_unicode=True),
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        r=M.Symbol("r", real=True),
        p=M.Symbol("p", positive=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, (tuple, list)):
        return repr(tuple(M.srepr(a) for a in v))
    if isinstance(v, (bool, type(None), str)):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    got = sympy_reference.measure("sympy_bela", src, lambda: run(sympy_bela, src))
    # SymPy 1.14 recursively expands this series until RecursionError. The
    # existing comparison tests that error behavior, not a successful series.
    # Cache only this audited failure, with the recursion limit in its key;
    # all other errors retain ReferenceCache's default no-error-caching policy.
    recursive_series = src == "elliptic_e(z, x).series(x, n=3)"
    case = [src, sys.getrecursionlimit()] if recursive_series else src

    def reference():
        expected = run(sympy, src)
        if recursive_series and expected == "ERR RecursionError":
            return json.dumps({"known_reference_error": expected})
        return expected

    expected = sympy_reference.expected(case, reference)
    if recursive_series and expected.startswith('{"known_reference_error":'):
        expected = json.loads(expected)["known_reference_error"]
    if recursive_series and expected == "ERR RecursionError":
        # Expand sqrt(1 - x*sin(t)**2) under the integral and integrate
        # the coefficients from 0 to z. The reference cannot compute it.
        b = sympy_bela
        x, z = b.symbols("x z")
        want = (
            z
            - x * (z - b.sin(2 * z) / 2) / 4
            - x**2 * (3 * z - 2 * b.sin(2 * z) + b.sin(4 * z) / 4) / 64
        )
        series = b.elliptic_e(z, x).series(x, n=3)
        assert series.getO() == b.Order(x**3, x)
        assert b.trigsimp((series.removeO() - want).expand(trig=True)) == 0
        return
    if src == "mathematica_code(elliptic_f(z, x))":
        # Already adopted: the first-kind integral must not become EllipticE.
        # Preserve evidence of 1.14's typo; only this reference is corrected.
        # Independent quadratures: test_mathematica_function_identity.py.
        assert expected == "'EllipticE[z, x]'"
        expected = "'EllipticF[z, x]'"
    assert got == expected


@pytest.mark.parametrize("digits", [15, 25, 40])
@pytest.mark.parametrize(
    "numerator, turns, m, re, im",
    [
        (
            529,
            3,
            2,
            "5.900478326906055026717265393679893723457477785",
            "-1.844865083207303388720388920762061241251551378",
        ),
        (
            528,
            2,
            2,
            "4.191922383882645453759022642373492708034461152",
            "-1.205783123973517919674562503226853197473717339",
        ),
        (
            530,
            -2,
            2,
            "-2.641233854884086545673131693193758153336474092",
            "1.353609119863314109855678893072771294925161696",
        ),
        (
            529,
            1,
            4,
            "1.999607780231572357291871503732131557059756008",
            "-0.703827143590446292649386767045123337637941450",
        ),
    ],
)
def test_elliptic_pi_keeps_digits_at_turning_point(digits, numerator, turns, m, re, im):
    # Independent quadrature: write t = sin(theta), a = 1/m, and split the
    # complete integral at t**2 = a. On the first half use t = sqrt(a)*sin(u),
    # and on the second use t**2 = a + (1-a)*sin(u)**2 to cancel the endpoint
    # singularity. The reduced incomplete integral is just the first half.
    M = sympy_bela
    n = -M.pi + M.I * M.asinh(M.Rational(numerator, 500))
    phi = (turns + M.Rational(1, 4 if m == 2 else 6)) * M.pi
    got = M.elliptic_pi(n, phi, m).evalf(digits)
    for value, expected in zip(got.as_real_imag(), (re, im), strict=True):
        target = M.Rational(expected)
        ulp = M.Integer(10) ** ((0 if abs(target) >= 1 else -1) - digits + 1)
        assert abs(M.Rational(value) - target) <= ulp


def test_a_circular_integral_past_a_pole():
    from sympy_bela.sympy import Rational, Symbol, elliptic_pi, pi, tan, zoo

    z = Symbol("z")
    # The integral of sec(t)**2 is tan(z) before t = pi/2, and diverges there.
    assert elliptic_pi(1, Rational(3, 2), 0) == tan(Rational(3, 2))
    assert elliptic_pi(1, pi / 2, 0) == elliptic_pi(1, pi, 0) == zoo
    assert elliptic_pi(1, 0, 0) == 0
    assert elliptic_pi(1, z, 0).has(elliptic_pi)
    assert elliptic_pi(2, z, 0).has(elliptic_pi)
