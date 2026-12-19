"""PR #30895: transform targets contribute symbols, not compound atoms."""

from pathlib import Path

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.integrals.transforms import IntegralTransform


@pytest.mark.parametrize(
    "name,extra",
    [
        ("MellinTransform", ()),
        ("InverseMellinTransform", (0, sympy_bela.oo)),
        ("LaplaceTransform", ()),
        ("InverseLaplaceTransform", (0,)),
        ("FourierTransform", ()),
        ("InverseFourierTransform", ()),
        ("SineTransform", ()),
        ("InverseSineTransform", ()),
        ("CosineTransform", ()),
        ("InverseCosineTransform", ()),
        ("HankelTransform", (0,)),
        ("InverseHankelTransform", (0,)),
        ("IntegralTransform", ()),
        ("CustomTransform", ()),
    ],
)
@pytest.mark.parametrize(
    "target_source,wanted",
    [
        ("s + 1", ("a", "s")),
        ("2*a*s", ("a", "s")),
        ("x + 1", ("a", "x")),
        ("1", ("a",)),
    ],
)
def test_target_scope_in_property_and_shared_kernel(name, extra, target_source, wanted):
    x, s, a = sympy_bela.symbols("x s a")
    f = sympy_bela.Function("f")
    ns = {"x": x, "s": s, "a": a}
    if name == "IntegralTransform":
        cls = IntegralTransform
    elif name == "CustomTransform":

        class CustomTransform(IntegralTransform):
            pass

        cls = CustomTransform
    else:
        cls = getattr(sympy_bela, name)
    target = sympy_bela.sympify(eval(target_source, ns))
    transform = cls(a * f(x), x, target, *extra)
    expected = {ns[name] for name in wanted}
    assert transform.free_symbols == expected
    # A shell-only fix would leave the shared Rust graph traversal incorrect.
    assert sympy_bela.Tuple(transform, a).free_symbols == expected


def test_complete_original_master_free_symbols():
    # Complete unedited function from pin 33ba4758, test_transforms.py:45.
    # Its module globals are transported from the corresponding native API.
    from sympy_bela.sympy.abc import a, s, x

    path = Path(__file__).with_name("data") / "master_transform_free_symbols.py.txt"
    namespace = {
        name: getattr(sympy_bela, name)
        for name in (
            "Function",
            "mellin_transform",
            "fourier_transform",
            "Symbol",
            "FourierTransform",
            "Subs",
            "Derivative",
        )
    }
    namespace.update(a=a, s=s, x=x)
    exec(compile(path.read_text(), str(path), "exec"), namespace)  # noqa: S102
    namespace["test_free_symbols"]()


def test_function_metaclass_symbols_are_not_an_instance_override():
    x = sympy_bela.Symbol("x")

    class OrdinaryFunction(sympy_bela.Function):
        pass

    assert OrdinaryFunction.free_symbols == set()
    expression = OrdinaryFunction(x)
    assert expression.free_symbols == {x}
    assert sympy_bela.Tuple(expression).free_symbols == {x}
    assert expression.diff(x) == sympy_bela.Derivative(expression, x)


def test_defined_function_free_symbol_override_reaches_shared_traversal():
    x, z = sympy_bela.symbols("x z")

    class ScopedFunction(sympy_bela.Function):
        @property
        def free_symbols(self):
            return {z}

    expression = ScopedFunction(x)
    assert expression.free_symbols == {z}
    assert sympy_bela.Tuple(expression).free_symbols == {z}


@pytest.mark.parametrize("argument", ["constant", "symbol"])
@pytest.mark.parametrize("container", ["tuple", "transform", "nested_transform"])
def test_free_symbol_callback_errors_do_not_leak(argument, container):
    class Marker(ValueError):
        def __str__(self):
            raise AssertionError("callback transport must not render the exception")

    original = Marker("unchanged", 17)

    class BadSymbols(sympy_bela.Function):
        @property
        def free_symbols(self):
            raise original

    x = sympy_bela.Symbol("x")
    expression = BadSymbols(1 if argument == "constant" else x)
    if container == "tuple":
        expression = sympy_bela.Tuple(expression)
    else:
        expression = sympy_bela.LaplaceTransform(expression, x, 1)
        if container == "nested_transform":
            expression = sympy_bela.Tuple(expression)
    with pytest.raises(Marker) as caught:
        _ = expression.free_symbols
    assert caught.value.args == ("unchanged", 17)
    assert sympy_bela.diff(x, x) == 1


def test_original_shifted_transforms_and_nonzero_chain_rule():
    x, s, a, y = sympy_bela.symbols("x s a y")
    f = sympy_bela.Function("f")
    assert sympy_bela.mellin_transform(f(x), x, s + 1).free_symbols == {s}
    assert sympy_bela.fourier_transform(f(x), x, 2 * a * s).free_symbols == {a, s}
    expected = 2 * sympy_bela.Subs(
        sympy_bela.Derivative(sympy_bela.FourierTransform(f(x), x, y), y), y, 2 * s
    )
    assert sympy_bela.FourierTransform(f(x), x, 2 * s).diff(s) == expected
    assert expected != 0


def test_original_inverse_laplace_of_shifted_transform_is_not_constant():
    s = sympy_bela.Symbol("s")
    t = sympy_bela.Symbol("t", real=True)
    f = sympy_bela.Function("f")
    inner = sympy_bela.LaplaceTransform(f(t), t, s - 2)
    # Exact additional test_laplace.py assertion in upstream #30895.
    assert sympy_bela.inverse_laplace_transform(
        inner, s, t
    ) == sympy_bela.InverseLaplaceTransform(inner, s, t, None)


def evaluate_known_transforms(expression):
    # Pin intentionally leaves transforms inside derivative Subs unevaluated.
    # Evaluate their known integral identities first to certify the chain rule,
    # rather than demand a new deep-doit simplification policy.
    replacements = {
        node: node.doit()
        for node in expression.atoms(sympy_bela.FourierTransform, sympy_bela.LaplaceTransform)
    }
    assert all(node != value for node, value in replacements.items())
    return expression.xreplace(replacements).doit()


def test_overlapping_target_differentiates_only_free_occurrences():
    x = sympy_bela.Symbol("x")
    transform = sympy_bela.LaplaceTransform(x, x, x + 1)
    assert transform.doit() == 1 / (x + 1) ** 2
    expected = -2 / (x + 1) ** 3
    derivative = transform.diff(x)
    derivative.doit()  # Must not reproduce master's invalid-variable-count crash.
    assert sympy_bela.simplify(evaluate_known_transforms(derivative) - expected) == 0


def test_substitution_changing_derivative_kind_does_not_panic():
    x = sympy_bela.Symbol("x")
    z = sympy_bela.Dummy("z")
    partial = sympy_bela.Derivative(sympy_bela.LaplaceTransform(x, z, x + 1), z, evaluate=False)
    substitution = sympy_bela.Subs(partial, z, x)
    result = substitution.doit()
    assert evaluate_known_transforms(result) == 0


def test_gaussian_target_derivative_is_not_zero():
    x, s = sympy_bela.symbols("x s")
    transform = sympy_bela.FourierTransform(sympy_bela.exp(-(x**2)), x, 2 * s)
    expected = (
        -8 * sympy_bela.pi ** sympy_bela.Rational(5, 2) * s * sympy_bela.exp(-4 * sympy_bela.pi**2 * s**2)
    )
    derivative = transform.diff(s)
    assert derivative != 0
    assert sympy_bela.simplify(evaluate_known_transforms(derivative) - expected) == 0
    assert expected.subs(s, 1).is_zero is False
