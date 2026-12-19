"""hyperexpand at non-real numeric arguments (lifted whole to polar
numbers) and the sums that reach it, against SymPy."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from just.benchmarks.speed_counters import delta, reader, stamp

CASES = [
    "Sum((exp(pi*I/2)/2)**n, (n, 0, oo)).rewrite(sqrt).doit()",
    "Sum((exp(pi*I/4)/2)**n, (n, 0, oo)).rewrite(sqrt).doit()",
    "Sum((exp(pi*I/3)/2)**n, (n, 0, oo)).rewrite(sqrt).doit().cancel()",
    "Sum((I/3)**n/factorial(n), (n, 0, oo)).doit()",
    "Sum(n*(I/3)**n, (n, 0, oo)).doit()",
    "Sum((I/2)**n/(n + 1), (n, 0, oo)).doit()",
    "hyperexpand(hyper([1], [], I/2))",
    "hyperexpand(hyper([1], [], -I/2))",
    "hyperexpand(hyper([1, 1], [2], I/2))",
    "hyperexpand(hyper([S.Half], [], I/2))",
    "hyperexpand(hyper([S.Half, 1], [Rational(3, 2)], -I/2))",
    "hyperexpand(hyper([1, 1], [2], 2*I))",
    "hyperexpand(hyper([], [S.Half], I))",
    "hyperexpand(hyper([], [Rational(3, 2)], -I/4))",
    "hyperexpand(hyper([Rational(1, 3)], [], 2*I))",
    "hyperexpand(hyper([S.Half, S.Half], [Rational(3, 2)], I))",
    "hyperexpand(hyper([1], [], (1 + I)/3))",
]


def run(M, c):
    ns = public(M)
    ns["n"] = M.Symbol("n", integer=True)
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "a, b, square", [("1/4", "5/4", False), ("1/3", "4/3", False), ("2", "1/3", True)]
)
def test_confluent_expansion_preserves_entire_function_on_complex_points(a, b, square):
    import mpmath as mp

    x = sympy_bela.Symbol("x")
    a, b = map(sympy_bela.Rational, (a, b))
    h = sympy_bela.hyper([a], [b], -(x**2) if square else x)
    candidate = sympy_bela.hyperexpand(h)
    with mp.workdps(60):
        for re, im in ((-2, 0), (1, 1), (0, 3), (4703, 28698)):
            scale = 10000 if re == 4703 else 1
            point = sympy_bela.Rational(re, scale) + sympy_bela.I * sympy_bela.Rational(im, scale)
            t = mp.mpc(re, im) / scale
            expected = mp.hyp1f1(
                mp.mpf(str(a.p)) / int(a.q),
                mp.mpf(str(b.p)) / int(b.q),
                -t * t if square else t,
            )
            parts = candidate.subs(x, point).evalf(45).as_real_imag()
            actual = mp.mpc(*(str(p) for p in parts))
            assert abs(actual - expected) < mp.mpf("1e-28") * max(1, abs(expected))


def test_contiguous_expansion_matches_both_sides_of_the_regular_singular_point():
    import mpmath as mp

    z = sympy_bela.Symbol("z")
    h = sympy_bela.hyper([4, 4], [sympy_bela.Rational(9, 2)], z)
    read = reader()
    start = stamp(read)
    expanded = sympy_bela.hyperexpand(h)
    work = delta(start, read)["instructions"]
    assert not expanded.has(sympy_bela.hyper)
    if sys.platform == "darwin":
        # This case used about two billion instructions in the old plan.
        assert work < 300_000_000
    with mp.workdps(60):
        for real, imag in ((1, 0), (1, 1), (5, -1)):
            point = (sympy_bela.Integer(real) + sympy_bela.I * imag) / 4
            expected = mp.hyp2f1(4, 4, mp.mpf(9) / 2, mp.mpc(real, imag) / 4)
            actual = mp.mpc(*(str(p) for p in expanded.subs(z, point).evalf(45).as_real_imag()))
            assert abs(actual - expected) < mp.mpf("1e-36") * max(1, abs(expected))
