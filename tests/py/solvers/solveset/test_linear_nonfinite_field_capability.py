"""Expression storage is not permission to eliminate over a nonfinite field."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("coefficient", ["oo", "-oo", "zoo", "I*oo"])
@pytest.mark.parametrize("api", ["matrix", "equations"])
def test_nonfinite_ground_coefficients_cannot_produce_finite_linear_solutions(
    coefficient, api
):
    x, y = sympy_bela.symbols("x y")
    value = eval(coefficient, public(sympy_bela))
    with pytest.raises(TypeError):
        if api == "matrix":
            sympy_bela.solve_linear_system(
                sympy_bela.Matrix([[value, 1, 0], [1, -1, 1]]), x, y
            )
        else:
            sympy_bela.solve([value * x + y, x - y - 1], [x, y])
    assert sympy_bela.Integer(2).is_finite is True
    assert sympy_bela.solve_linear_system(
        sympy_bela.Matrix([[2, 1, 0], [1, -1, 1]]), x, y
    ) == {
        x: sympy_bela.Rational(1, 3),
        y: -sympy_bela.Rational(2, 3),
    }


@pytest.mark.parametrize(
    "coefficient", ["1", "2", "I", "I/2", "sqrt(2)", "pi", "sin(a)"]
)
def test_finite_and_symbolic_coefficient_paths_remain_compatible(coefficient):
    def run(module):
        x, y, a = module.symbols("x y a")
        namespace = public(module)
        namespace["a"] = a
        value = eval(coefficient, namespace)
        return module.srepr(
            module.solve_linear_system(module.Matrix([[value, 1, 0], [1, -1, 1]]), x, y)
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("form", ["equations", "augmented", "pair"])
@pytest.mark.parametrize("special", ["oo", "zoo", "nan"])
def test_linsolve_refuses_nonfinite_linear_data(form, special):
    s = sympy_bela
    x, y = s.symbols("x y")
    value = getattr(s, special)
    if form == "equations":
        system = [value * x, x + y - 1]
    elif form == "augmented":
        system = s.Matrix([[value, 0, 0], [1, 1, 1]])
    else:
        system = (s.Matrix([[value, 0], [1, 1]]), s.Matrix([0, 1]))
    with pytest.raises(TypeError, match="finite coefficients"):
        s.linsolve(system, x, y)
