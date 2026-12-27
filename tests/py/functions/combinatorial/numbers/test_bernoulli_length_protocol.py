"""Bernoulli's prime sieve checks the Python list length/allocation protocol."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "index",
    [
        "0",
        "1",
        "2",
        "6",
        "500",
        "1000",
        "2**61",
        "2**63-2",
        "2**63",
        "2**64",
        "2**64+1",
        "2**64+2",
        "2**128",
        "2**128+1",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "bernoulli({n})",
        "bernoulli({n},1)",
        "zeta(1-({n}))",
        "zeta(1-({n}),1)",
    ],
)
def test_bernoulli_length_protocol(index, operation):
    source = operation.format(n=index)

    def run(module):
        namespace = public(module)
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = run(sympy)
    if operation.startswith("zeta") and isinstance(expected, tuple):
        # The value is finite: keep it instead of expanding it.
        order = 1 - eval(index)
        expected = f"zeta(Integer({order}))"
    assert run(sympy_bela) == expected
    assert run(sympy_bela) == expected
