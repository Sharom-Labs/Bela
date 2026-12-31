"""The functions of `sympy_bela` itself have docstrings, and their examples
are right."""

import doctest

import pytest
import sympy_bela

FUNCTIONS = [n for n in sympy_bela.__all__ if n != "sympy"]
# These change the process, or are no function.
PLAIN = {"install_as_sympy", "set_num_threads", "LambdifyFallbackWarning"}


@pytest.mark.parametrize("name", FUNCTIONS)
def test_docstring(name):
    doc = getattr(sympy_bela, name).__doc__
    assert doc and doc.strip()
    test = doctest.DocTestParser().get_doctest(doc, {}, name, name, 0)
    assert test.examples or name in PLAIN
    output = []
    assert not doctest.DocTestRunner().run(test, out=output.append).failed, output
