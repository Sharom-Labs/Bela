"""A reference must be SymPy's own answer (tests/py/support/reference_engine.py)."""

import pristine_python
import pytest
from pristine_python import PristinePython
from reference_cache import ReferenceCache, reference_identity
from reference_engine import WrongEngine, only_sympy


@pytest.fixture
def cache(tmp_path):
    return ReferenceCache(tmp_path, "cached", {"hash_seed": "0"}, only_sympy)


def _simplified(engine):
    x = engine.Symbol("x")
    return engine.srepr(engine.simplify(engine.sin(x) ** 2 + engine.cos(x) ** 2 + x))


def test_the_engine_of_a_reference_is_checked(cache, tmp_path):
    import sympy
    import sympy_bela.sympy

    with pytest.raises(WrongEngine):
        cache.expected("bela", lambda: _simplified(sympy_bela.sympy))
    with pytest.raises(WrongEngine):
        cache.expected("nobody", lambda: "answer")
    # Functions without Python code, and no function at all.
    symbol = sympy_bela.sympy.Symbol("x")
    with pytest.raises(WrongEngine):
        cache.expected("native", lambda: str(symbol.subs(symbol, 1)))
    with pytest.raises(WrongEngine):
        cache.expected("attribute", lambda: str(symbol.is_Atom))
    assert not list(tmp_path.glob("*.json"))
    assert cache.expected("of a class", lambda: str(sympy.Symbol.is_Atom)) == "True"
    answer = cache.expected("sympy", lambda: _simplified(sympy))
    assert answer == "Add(Symbol('x'), Integer(1))"
    assert len(list(tmp_path.glob("*.json"))) == 2


def test_the_engine_of_a_child_is_checked(cache):
    runner = PristinePython()
    program = "import sys, importlib; print(importlib.import_module(sys.argv[1]).S(1))"

    def answer(engine):
        result = runner.run(program, [engine])
        assert result.returncode == 0, result.stderr
        return result.stdout

    try:
        assert cache.expected("sympy", lambda: answer("sympy")) == "1\n"
        with pytest.raises(AssertionError, match="ran bela"):
            cache.expected("bela", lambda: answer("sympy_bela.sympy"))
        # Outside a reference the same child may.
        assert pristine_python.REFERENCE_SEED is None
        assert answer("sympy_bela.sympy") == "1\n"
    finally:
        runner.close()


def test_a_changed_helper_is_another_reference(tmp_path):
    test, helper = tmp_path / "test_it.py", tmp_path / "its_helper.py"
    test.write_text("from its_helper import f\n")
    helper.write_text("f = 1\n")
    before = reference_identity(test)
    assert reference_identity(test) == before
    helper.write_text("# A comment.\nf  =  1\n")
    assert reference_identity(test) == before
    helper.write_text("f = 2\n")
    assert reference_identity(test) != before
