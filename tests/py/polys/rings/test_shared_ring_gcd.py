"""PolyElement GCD kernels agree with live SymPy through both adapters."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr

OPERATIONS = [
    ("heuristicgcd", "heugcd", "x"),
    ("heuristicgcd", "heugcd", "x,y"),
    ("heuristicgcd", "heugcd", "x,y,z"),
    ("modulargcd", "modgcd_univariate", "x"),
    ("modulargcd", "modgcd_bivariate", "x,y"),
    ("modulargcd", "modgcd_multivariate", "x,y,z"),
    ("modulargcd", "func_field_modgcd", "x"),
    ("modulargcd", "func_field_modgcd", "x,y"),
]


def capture(function):
    try:
        result = function()
        return (
            "ok",
            tuple(str(v) for v in result),
            tuple(type(v).__name__ for v in result),
        )
    except Exception as exc:  # noqa: BLE001 - exception class and message are oracle data
        return type(exc).__name__, str(exc)


def ring(lib, gens, algebraic=False, order="lex"):
    domain = lib.QQ.algebraic_field(lib.sqrt(2)) if algebraic else lib.ZZ
    return importlib.import_module(f"{lib.__name__}.polys.rings").ring(
        gens, domain, order=order
    )[0]


@pytest.mark.parametrize("module,name,gens", OPERATIONS)
@pytest.mark.parametrize(
    "pair",
    [
        ("0", "0"),
        ("0", "-2*x+2"),
        ("-2*x+2", "0"),
        ("2", "-4"),
        ("(x-1)**2*(x+2)", "(x-1)*(x+3)"),
        ("3*x**3-3*x", "6*x**2-6"),
    ],
)
def test_gcd_parity(module, name, gens, pair):
    def run(lib):
        r = ring(lib, gens, name == "func_field_modgcd")
        f, g = (r.from_expr(lib.sympify(v)) for v in pair)
        function = getattr(
            importlib.import_module(f"{lib.__name__}.polys.{module}"), name
        )
        return capture(lambda: function(f, g))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("module,name,gens", OPERATIONS)
@pytest.mark.parametrize("wrong", [None, 1, 0.5, "x", "symbol", "integer"])
@pytest.mark.parametrize("position", [0, 1])
def test_gcd_bad_operand(module, name, gens, wrong, position):
    def run(lib):
        r = ring(lib, gens, name == "func_field_modgcd")
        args = [r.one, r.one]
        value = (
            lib.Symbol("x")
            if wrong == "symbol"
            else lib.Integer(1)
            if wrong == "integer"
            else wrong
        )
        args[position] = value
        function = getattr(
            importlib.import_module(f"{lib.__name__}.polys.{module}"), name
        )
        return capture(lambda: function(*args))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("module,name,gens", OPERATIONS)
def test_gcd_ring_assertion(module, name, gens):
    def run(lib):
        r = ring(lib, gens, name == "func_field_modgcd")
        other = ring(lib, "q")
        function = getattr(
            importlib.import_module(f"{lib.__name__}.polys.{module}"), name
        )
        return capture(lambda: function(r.one, other.one))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("module,name,gens", OPERATIONS)
def test_gcd_domain_assertion(module, name, gens):
    def run(lib):
        r = importlib.import_module(f"{lib.__name__}.polys.rings").ring(gens, lib.QQ)[0]
        function = getattr(
            importlib.import_module(f"{lib.__name__}.polys.{module}"), name
        )
        return capture(lambda: function(r.one, r.one))

    assert run(sr) == run(sp)


@pytest.mark.parametrize(
    "name", ["heugcd", "modgcd_univariate", "modgcd_bivariate", "modgcd_multivariate"]
)
@pytest.mark.parametrize("pair", [(0, 0), (0, 1), (1, 0), (1, 1)])
def test_gcd_zero_generator_quirks(name, pair):
    def run(lib):
        r = ring(lib, ())
        args = [r.from_expr(lib.Integer(n)) for n in pair]
        module = "heuristicgcd" if name == "heugcd" else "modulargcd"
        function = getattr(
            importlib.import_module(f"{lib.__name__}.polys.{module}"), name
        )
        return capture(lambda: function(*args))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("pair", [("0", "0"), ("0", "x"), ("x", "0"), ("x", "x")])
def test_bivariate_gcd_univariate_ring(pair):
    def run(lib):
        r = ring(lib, "x")
        args = [r.from_expr(lib.sympify(n)) for n in pair]
        function = importlib.import_module(
            f"{lib.__name__}.polys.modulargcd"
        ).modgcd_bivariate
        return capture(lambda: function(*args))

    assert run(sr) == run(sp)


def test_native_gcd_releases_gil():
    """Preserve the old modular binding's detached computation path."""
    import sys
    import threading

    r = ring(sr, "x,y,z")
    x, y, z = r.gens
    common = (x - y * z + 3) ** 3
    f, g = common * (x**4 * z - y**3), common * (x**3 + y**2 + z**4)
    function = importlib.import_module("sympy_bela.sympy.polys.modulargcd").modgcd_multivariate
    expected = function(f, g)  # warm result conversion/imports before GIL test
    ready, start, seen = (threading.Event() for _ in range(3))

    def observer():
        ready.set()
        start.wait()
        f[(0, 0, 0)] = 999
        seen.set()

    interval = sys.getswitchinterval()
    thread = threading.Thread(target=observer)
    try:
        sys.setswitchinterval(1000)
        thread.start()
        ready.wait()
        start.set()
        result = function(f, g)
        assert seen.is_set(), "native GCD held the GIL for its entire computation"
        assert str(result) == str(expected), (
            "detached GCD did not snapshot mutable inputs"
        )
    finally:
        sys.setswitchinterval(interval)
        start.set()
        thread.join()
