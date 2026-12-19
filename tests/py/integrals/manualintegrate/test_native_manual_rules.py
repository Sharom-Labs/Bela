"""Rule dataclasses retain their public structure around shared descriptors."""

import importlib
import inspect

import pytest
import sympy_bela.sympy as sympy_bela

m = importlib.import_module("sympy_bela.sympy.integrals.manualintegrate")
reference = importlib.import_module("sympy.integrals.manualintegrate")


def test_rule_dataclasses_and_abstract_bases():
    for name in ("Rule", "AtomicRule", "TrigRule", "HyperbolicRule", "IRule"):
        assert inspect.isabstract(getattr(m, name))
    x = sympy_bela.Symbol("x")
    for name, cls in m._CLASSES.items():
        assert not inspect.isabstract(cls), name
    rule = m.ConstantRule(sympy_bela.Integer(2), x)
    assert repr(rule) == "ConstantRule(integrand=2, variable=x)"
    assert rule == m.ConstantRule(sympy_bela.Integer(2), x)
    assert rule.eval() == 2 * x
    assert isinstance(rule, m.Rule)


def test_live_fields_and_nested_lists_are_not_cached():
    x = sympy_bela.Symbol("x")
    child = m.ConstantRule(sympy_bela.Integer(2), x)
    children = [child]
    parent = m.AddRule(2 * x, x, children)
    evaluate = parent.eval
    contains = parent.contains_dont_know
    assert evaluate() == 2 * x
    assert contains() is False
    child.integrand = sympy_bela.Integer(3)
    assert evaluate() == 3 * x
    children.append(m.DontKnowRule(sympy_bela.sin(x), x))
    assert contains() is True
    assert evaluate() == 3 * x + sympy_bela.Integral(sympy_bela.sin(x), x)
    children.clear()
    assert evaluate() == 0
    assert contains() is False


def test_python_subclass_inherits_the_concrete_schema():
    class Custom(m.ConstantRule):
        pass

    x = sympy_bela.Symbol("x")
    assert Custom(sympy_bela.Integer(3), x).eval() == 3 * x
    assert m.AddRule(x, x, [Custom(sympy_bela.Integer(3), x)]).eval() == 3 * x


def test_keyword_self_and_saved_methods_use_the_same_kernel():
    x = sympy_bela.Symbol("x")
    p = m.PowerRule(x**2, x, x, sympy_bela.Integer(2))
    assert m.PowerRule.eval(self=p) == p.eval() == p.eval.__call__()
    assert m.PowerRule.eval(p) == x**3 / 3
    with pytest.raises(TypeError, match="unexpected keyword"):
        p.eval(unexpected=1)
    with pytest.raises(TypeError):
        p.eval(p)


@pytest.mark.parametrize("name", ["manualintegrate", "integral_steps"])
def test_entry_signatures_and_results(name):
    assert inspect.signature(getattr(m, name)) == inspect.signature(
        getattr(reference, name)
    )
    x = sympy_bela.Symbol("x")
    f = getattr(m, name)
    result = f(x**2, x)
    assert result == f(x**2, x)
    if name == "integral_steps":
        assert isinstance(result, m.PowerRule)
        assert result.eval() == x**3 / 3
        result.exp = sympy_bela.Integer(3)
        assert result.eval() != f(x**2, x).eval()


@pytest.mark.parametrize("name", list(m._CLASSES))
def test_own_method_signatures(name):
    cls = getattr(m, name)
    original = getattr(reference, name)
    for method in ("eval", "contains_dont_know"):
        if method not in original.__dict__:
            continue
        # Return annotations are not part of the shared argument signature.
        assert (
            inspect.signature(getattr(cls, method)).parameters
            == inspect.signature(getattr(original, method)).parameters
        )
    # CompleteSquareRule inherits the RewriteRule descriptor, as in SymPy.
