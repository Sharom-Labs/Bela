"""Calling a Lambda against SymPy: the body is ``xreplace``d, so a body
that is a parameter gives its argument unsympified (``Id('b') == 'b'``)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "Id('b')",
    "Id([1, 2])",
    "S.IdentityFunction(3)",
    "Lambda((x, y), y)('a', [1])",
    "Lambda(x, sin(x))('b')",
    "Lambda(x, x + 1)(2)",
    "Lambda(x, 1)('a')",
    "Lambda((x, y), x + y)(1, 2)",
    "Lambda(x, x)(1, 2)",
    "Lambda((x, (y, z)), y)(1, (2, 3))",
]


def run(M, src):
    ns = dict(vars(M))
    ns.update({k: M.Symbol(k) for k in "xyz"})
    try:
        r = eval(src, ns)
        return f"{type(r).__name__}: {r!r}"
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_lambda_identity_and_raw_nested_arguments():
    x, y = sympy_bela.symbols("x y")
    marker = object()
    assert sympy_bela.Lambda((x, y), x)(marker, 2) is marker

    class Pair:
        _iterable = False  # The old Lambda probe intentionally ignores it.

        def __iter__(self):
            return iter([marker, 2])

    assert sympy_bela.Lambda(((x, y),), x)(Pair()) is marker


def test_nested_iterator_exception_identity():
    x, y = sympy_bela.symbols("x y")
    marker = RuntimeError("nested lambda argument")

    class Broken:
        def __iter__(self):
            raise marker

    with pytest.raises(RuntimeError) as error:
        sympy_bela.Lambda(((x, y),), x)(Broken())
    assert error.value is marker
