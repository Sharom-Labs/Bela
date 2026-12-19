"""Public system-check diagnostics are shared by Python and C adapters."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("checker", ["checkodesol", "checksysodesol"])
@pytest.mark.parametrize("explicit", [False, True])
def test_system_function_argument(checker, explicit):
    results = []
    for module in (sp, sr):
        x = module.Symbol("x")
        f, g = module.Function("f")(x), module.Function("g")(x)
        equations = [module.diff(f, x) - f, module.diff(g, x) - g]
        solutions = [module.Eq(f, module.exp(x)), module.Eq(g, module.exp(x))]
        function = getattr(
            importlib.import_module(module.__name__ + ".solvers.ode.subscheck"), checker
        )
        try:
            result = function(equations, solutions, func=[f, g] if explicit else None)
            results.append((type(result), result))
        except Exception as error:  # noqa: BLE001 - oracle data
            results.append((type(error).__name__, str(error)))
    assert results[0] == results[1]


def test_symbolic_tuple_solution_preserves_raw_list():
    results = []
    for module in (sp, sr):
        x = module.Symbol("x")
        f = module.Function("f")(x)
        solutions = module.Tuple(module.Eq(f, module.exp(x)), module.Eq(f, x))
        result = module.checkodesol(module.diff(f, x) - f, solutions)
        assert isinstance(result, module.Tuple)
        assert len(result) == 1
        assert isinstance(result[0], list)
        assert isinstance(result[0][0], module.Tuple)
        assert result[0][0][0] is module.S.true
        assert isinstance(result[0][0][1], module.Integer)
        results.append([(str(pair[0]), str(pair[1])) for pair in result[0]])
        with pytest.raises(TypeError, match="unhashable type: 'list'"):
            hash(result)
        raw = result[0]
        raw.append(module.Tuple(1, 2))
        assert len(result[0]) == 3
        assert result[:][0] is not raw
        assert result[:][0] == raw
    assert results[0] == results[1]
