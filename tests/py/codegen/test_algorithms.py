"""sympy.codegen.algorithms (Newton's method ASTs) against SymPy: the
generated AST across options, the delta_fn callback and argument errors."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display
from sympy.codegen import algorithms as source
from sympy_bela.sympy.codegen import algorithms as native


@pytest.mark.parametrize("function", [False, True])
@pytest.mark.parametrize(
    "options",
    [
        {},
        {"debug": True},
        {"itermax": 7, "counter": "i"},
        {"bounds": (0, 2)},
        {"cse": True},
        {"atol": "Rational(1,100)", "rtol": 0},
    ],
)
def test_ast_matches_source(function, options):
    def run(lib, module):
        kwargs = {
            k: lib.sympify(v) if isinstance(v, str) else v for k, v in options.items()
        }
        x = lib.Symbol("x")
        op = module.newtons_method_function if function else module.newtons_method
        return lib.srepr(op(x**2 - 2, x, delta=lib.Symbol("dx"), **kwargs))

    assert run(sympy_bela, native) == run(sympy, source)


def test_callback_is_called_with_original_arguments():
    x = sympy_bela.Symbol("x")
    expression = x**2 - 2
    calls = []

    def delta(e, variable):
        calls.append((e is expression, variable is x))
        return sympy_bela.Integer(3)

    result = native.newtons_method(
        expression, x, delta=sympy_bela.Symbol("dx"), delta_fn=delta
    )
    assert calls == [(True, True)]
    assert result.has(native.Assignment(sympy_bela.Symbol("dx"), 3))


def test_missing_parameters_and_unknown_forwarded_keywords():
    x, y = sympy_bela.symbols("x y")
    with pytest.raises(ValueError, match="Missing symbols in params: y"):
        native.newtons_method_function(x**2 - y, x)
    with pytest.raises(TypeError, match="unexpected keyword"):
        native.newtons_method_function(x**2 - 2, x, bogus=True)


def test_explicit_none_and_delta_collision_match_source():
    def run(lib, module):
        x, d_x = lib.symbols("x d_x")
        method = module.newtons_method(
            x**2 - 2,
            x,
            delta=None,
            counter=None,
            itermax=None,
            handle_nan=None,
            bounds=None,
        )
        function = module.newtons_method_function(x**2 - d_x, x, params=[x, d_x])
        default_params = module.newtons_method_function(x**2 - 2, x, params=None)
        return [
            re.sub(r"_Dummy_\d+", "_Dummy", str(value))
            for value in (method, function, default_params)
        ]

    assert_relational_display(run(sympy_bela, native), run(sympy, source))
