"""Browser regressions, executed in the wheel's Pyodide interpreter."""


# Byte-for-byte pinned SymPy 1.14 reference. Native expectations are also
# generated directly from SymPy in tests/py/tooling/benchmarks/wasm/.
def check_smoke(results):
    expected = [
        "x**3 + 3*x**2 + 3*x + 1",
        "(x - 1)*(x + 1)",
        "x*cos(x) + sin(x)",
        "sin(x)",
        "[-sqrt(2), sqrt(2)]",
        "-2",
        "1",
        "1",
        "1 + x + x**2/2 + x**3/6 + O(x**4)",
        "3.14159265358979323846264338328",
        "1/2",
        r"\int x^{2}\, dx",
    ]
    assert results == expected, (results, expected)


def check_recursion():
    import sympy_bela.sympy as S

    x = S.Symbol("recursion_smoke_x")
    assert S.diff(S.sin(x), x) == S.cos(x)
    # Held nodes avoid constructing deep expressions through evaluation first.
    value = x
    for _ in range(5000):
        value = S.sin(value, evaluate=False)
    for name, operation in (
        ("diff", lambda expr: S.diff(expr, x)),
        ("str", str),
    ):
        try:
            operation(value)
        except RecursionError:
            pass
        else:
            raise AssertionError(f"deep {name} did not raise RecursionError")
    # A JS/Wasm stack trap must not kill or poison Pyodide.
    del value
    assert S.diff(x**2, x) == 2 * x


def check_stats():
    from sympy_bela.sympy import pi, sqrt
    from sympy_bela.sympy.stats import Normal, density

    # Exercises the cached distribution formula in actual wasm32 code.
    assert density(Normal("X", 0, 1))(0) == sqrt(2) / (2 * sqrt(pi))
    assert density(Normal("Y", 0, 2))(0) == sqrt(2) / (4 * sqrt(pi))


def check_mpmath():
    from importlib.metadata import version

    import sympy_bela.sympy as S
    import mpmath

    assert version("mpmath") == "1.4.1", version("mpmath")
    x = S.Symbol("x")
    f = S.lambdify(x, S.sin(x), "mpmath")
    with mpmath.workdps(35):
        result = f(mpmath.mpf(S.Rational(7, 10)))
        expected = mpmath.mpf("0.64421768723769105367261435139872018")
        assert abs(result - expected) < mpmath.mpf("1e-33")


def check_full_simplify():
    import sympy_bela.sympy as S
    from sympy_bela import full_simplify

    x = S.Symbol("x", real=True)
    source = 3 * S.sin(x) - 4 * S.sin(x) ** 3
    assert full_simplify(source, timeout_ms=2000) == S.sin(3 * x)
    assert full_simplify(source, timeout_ms=0) == S.simplify(source)
