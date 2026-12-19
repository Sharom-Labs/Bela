"""AssocOp's raw typed argument/keyword cache keys preserve representatives."""

import itertools
from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CALLS = [
    "op(e,2)",
    "op(e,Integer(2))",
    "op(e,2,evaluate=True)",
    "op(e,2,evaluate=False)",
    "op(e,2,evaluate=None)",
    "op(e,Integer(2),_sympify=True)",
    "op(e,Integer(2),_sympify=False)",
    "op(e,Integer(2),evaluate=False,_sympify=True)",
    "op(e,Integer(2),_sympify=True,evaluate=False)",
]


def setup(module):
    import_module(module.__name__ + ".core.cache").clear_cache()
    x, y = module.symbols("signature_x signature_y")
    f = module.Function("signature_f")
    return module.Subs(f(x), x, 0), module.Subs(f(y), y, 0)


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
@pytest.mark.parametrize("left,right", list(itertools.product(CALLS, repeat=2)))
def test_constructor_call_signature(constructor, left, right):
    def run(module):
        a, b = setup(module)
        ns = vars(module).copy()
        ns.update(op=getattr(module, constructor), e=a)
        first = eval(left, ns)
        ns["e"] = b
        second = eval(right, ns)
        return module.srepr(first), module.srepr(second)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
@pytest.mark.parametrize("helper", ["_from_args", "_new_rawargs"])
def test_raw_helper_does_not_share_constructor_cache(constructor, helper):
    def run(module):
        a, b = setup(module)
        op = getattr(module, constructor)
        instance = op(a, 2, evaluate=False)
        make = getattr(instance, helper)

        def raw(e):
            args = (e, module.Integer(2))
            return make(args) if helper == "_from_args" else make(*args)

        return module.srepr(raw(a)), module.srepr(raw(b))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
@pytest.mark.parametrize(
    "flag", ["None", "True", "False", "0", "1", "0.0", "1.0", "[]", "[1]", "()", "(1,)"]
)
def test_constructor_evaluate_value_key(constructor, flag):
    def run(module):
        a, b = setup(module)
        ns = vars(module).copy()
        ns.update(op=getattr(module, constructor), e=a)
        first = eval("op(e,2,evaluate=" + flag + ")", ns)
        ns["e"] = b
        second = eval("op(e,2,evaluate=" + flag + ")", ns)
        return module.srepr(first), module.srepr(second)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
@pytest.mark.parametrize(
    "left,right",
    [
        ("1", "True"),
        ("1", "Integer(1)"),
        ("(1,)", "(1.0,)"),
        ("[1]", "[1]"),
        ("nan_flag", "nan_flag"),
        ("nan_flag", 'float("nan")'),
    ],
)
def test_evaluate_key_raw_equality(constructor, left, right):
    def run(module):
        a, b = setup(module)
        ns = vars(module).copy()
        ns.update(
            op=getattr(module, constructor), e=a, nan_flag=float("nan"), float=float
        )
        first = eval("op(e,2,evaluate=" + left + ")", ns)
        ns["e"] = b
        second = eval("op(e,2,evaluate=" + right + ")", ns)
        return module.srepr(first), module.srepr(second)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "operation", ["e+2", "2+e", "e-2", "2-e", "e*2", "2*e", "-e", "e/2", "2/e"]
)
def test_unevaluated_operator_constructor_cache(operation):
    def run(module):
        a, b = setup(module)
        ns = vars(module).copy()
        with module.evaluate(False):
            ns["e"] = a
            first = eval(operation, ns)
            ns["e"] = b
            second = eval(operation, ns)
        return module.srepr(first), module.srepr(second)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "operation", ["e+2", "e*2", "Add(e,2,evaluate=False)", "Mul(e,2,evaluate=False)"]
)
def test_evaluate_parameter_changes_start_new_cache_epoch(operation):
    def run(module):
        a, b = setup(module)
        ns = vars(module).copy()
        ns["e"] = a
        with module.evaluate(False):
            first = eval(operation, ns)
        ns["e"] = b
        with module.evaluate(False):
            second = eval(operation, ns)
        return module.srepr(first), module.srepr(second)

    assert run(sympy_bela) == run(sympy)
