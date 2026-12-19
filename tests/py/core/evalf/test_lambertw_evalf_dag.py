"""Shared pure Lambert W nodes retain exact public evalf rounding."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "source",
    [
        "Rational(1, 10)",
        "Rational(-1, 10)",
        "1 + I",
        "-1/E + Rational(1, 2)**40",
    ],
)
@pytest.mark.parametrize("branch", [-1, 0, 1])
@pytest.mark.parametrize("digits", [8, 20, 60])
def test_shared_lambertw_components_match_sympy_bits(source, branch, digits):
    def run(module):
        point = eval(source, vars(module))
        w = module.LambertW(point, branch, evaluate=False)
        # Preserve the DAG rather than simplifying away repeated W nodes.
        a = module.Add(w, 1, evaluate=False)
        b = module.Add(w, -1, evaluate=False)
        value = module.Add(
            module.Pow(a, 2, evaluate=False),
            module.Pow(b, 3, evaluate=False),
            evaluate=False,
        )
        result = value.evalf(digits)
        return tuple(
            part._mpf_ if part.is_Float else str(part) for part in result.as_real_imag()
        )

    assert run(sympy_bela) == run(sympy)
