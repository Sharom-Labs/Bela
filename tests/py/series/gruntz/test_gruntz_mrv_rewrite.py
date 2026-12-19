"""The gruntz mrv and rewrite helpers against SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("source", ["x", "exp(x)", "exp(x) + x", "log(x)", "5"])
def test_mrv_roundtrip(source):
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.series.gruntz")
        x = lib.Symbol("x")
        original = lib.sympify(source)
        omega, rewritten = module.mrv(original, x)
        assert isinstance(omega, module.SubsSet)
        assert isinstance(omega.rewrites, dict)
        assert omega.do_subs(rewritten) == original


@pytest.mark.parametrize("source", ["exp(2*x)", "exp(x) + exp(-x)"])
def test_rewrite_matches_reference_and_preserves_input(source):
    results = []
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.series.gruntz")
        x, w = lib.symbols("x w", positive=True)
        original = lib.sympify(source, locals={"x": x})
        omega, rewritten = module.mrv(original, x)
        before = dict(omega), dict(omega.rewrites)
        result = module.rewrite(rewritten, omega, x, w)
        expected = 1 / w if source != "exp(x) + exp(-x)" else w + 1 / w
        assert lib.simplify(result[0] - expected) == 0
        results.append(tuple(map(str, result)))
        assert (dict(omega), dict(omega.rewrites)) == before
    assert results[0] == results[1]


def test_rewrite_rejects_plain_mapping_before_sympifying():
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.series.gruntz")
        with pytest.raises(TypeError, match="Omega should be an instance of SubsSet"):
            module.rewrite(object(), {}, object(), object())
