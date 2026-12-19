"""#29121: invert the original function before automatic reconstruction.

No captured outputs: expected forms follow product-to-sum and cos(atan(u)).
The pinned master +I restoration is wrong for odd hyperbolic terms.
"""

import importlib

import mpmath as mp
import pytest
import sympy_bela.sympy as s

fu = importlib.import_module("sympy_bela.sympy.simplify.fu")


def originals(m, x):
    # Both exact final PR inputs, including the original z/z1 source forms.
    z = (-m.sinh((x - 2 * m.I * m.atan(m.sinh(x / 2))) / 4)) * m.sinh(
        (x + 2 * m.I * m.atan(m.sinh(x / 2))) / 4
    )
    first = z
    z = m.cosh(x / 4 + m.I / 2 * m.atan(m.sinh(x / 2))) * m.cosh(
        -x / 4 + m.I / 2 * m.atan(m.sinh(x / 2))
    )
    z1 = (
        -m.I
        * m.sinh(x / 4 + m.I / 2 * m.atan(m.sinh(x / 2)))
        * -m.I
        * m.sinh(-x / 4 + m.I / 2 * m.atan(m.sinh(x / 2)))
    )
    return first, m.cosh(x / 2) * (z - z1)


def expected(m, x):
    return (
        -m.cosh(x / 2) / 2 + 1 / (2 * m.sqrt(m.sinh(x / 2) ** 2 + 1)),
        m.cosh(x / 2) / m.sqrt(m.sinh(x / 2) ** 2 + 1),
    )


# Fixed regular points, not a filter that silently drops poles or failures.
POINTS = [
    ("-3", "0"),
    ("-0.4", "0"),
    ("0.142857142857142857", "0"),
    ("0.666666666666666667", "0"),
    ("2", "0"),
    ("0.333333333333333333", "0.2"),
    ("-0.666666666666666667", "2"),
    ("0.5", "4"),
    ("0.5", "-4"),
    ("-0.6", "7"),
    ("-0.6", "-7"),
]


def numeric(expression, replacements):
    value = expression.subs(replacements).evalf(85)
    real, imaginary = value.as_real_imag()
    assert real.is_finite is True and imaginary.is_finite is True
    return mp.mpc(str(real), str(imaginary))


def assert_same_symbols(actual, reference, original):
    assert actual.free_symbols == reference.free_symbols
    assert actual.free_symbols <= original.free_symbols
    assert actual.atoms(s.Dummy) <= original.atoms(s.Dummy)


@pytest.mark.parametrize("assumptions", [{}, {"real": True}, {"complex": True}])
@pytest.mark.parametrize("parameterized", [False, True])
def test_both_originals_and_parameter_assumption_neighborhoods(
    assumptions, parameterized
):
    x = s.Symbol("x", **assumptions)
    a, b = s.symbols("a b", **assumptions)
    q = a * x + b if parameterized else x
    for index, (original, required) in enumerate(
        zip(originals(s, q), expected(s, q), strict=True)
    ):
        result = s.trigsimp(original)
        if not parameterized and not assumptions:
            assert result == required  # both exact final original assertions
        # A real second expression may legitimately simplify to the constant
        # one; no canonical-form requirement is imposed on the neighborhoods.
        assert result.free_symbols <= original.free_symbols
        assert result.atoms(s.Dummy) <= original.atoms(s.Dummy)
        if index == 0 or not assumptions.get("real"):
            assert result.free_symbols == required.free_symbols
        parameters = [
            (s.Rational(2, 3), -s.Rational(1, 5)),
            (-s.Rational(1, 2), s.Rational(1, 3)),
        ]
        if not assumptions.get("real"):
            parameters.append(
                (s.Rational(2, 3) + s.I / 7, -s.Rational(1, 5) + s.I / 11)
            )
        if not parameterized:
            parameters = [(None, None)]
        for avalue, bvalue in parameters:
            for real, imag in POINTS[:5] if assumptions.get("real") else POINTS:
                with mp.workdps(90):
                    replacements = {x: s.Float(real, 90) + s.I * s.Float(imag, 90)}
                    if parameterized:
                        replacements.update({a: avalue, b: bvalue})
                    effective = numeric(q, replacements)
                    # Explicitly certify regularity at EVERY test point,
                    # including both sides of the complex cosh/sqrt branch.
                    assert abs(1 + mp.sinh(effective / 2) ** 2) > mp.mpf("0.01")
                    actual = numeric(result, replacements)
                    untouched = numeric(original, replacements)
                    assert abs(actual - untouched) < mp.mpf("1e-70") * (
                        1 + abs(untouched)
                    )


def test_original_early_pr_matrix_simplify_input():
    x = s.Symbol("x")
    F = s.sqrt(s.cosh(x / 2)) * s.Matrix(
        [
            s.cosh(x / 4 + s.I / 2 * s.atan(s.sinh(x / 2))),
            -s.I * s.sinh(x / 4 + s.I / 2 * s.atan(s.sinh(x / 2))),
            s.cosh(-x / 4 + s.I / 2 * s.atan(s.sinh(x / 2))),
            -s.I * s.sinh(-x / 4 + s.I / 2 * s.atan(s.sinh(x / 2))),
        ]
    )
    original = F[0] * F[2] - F[1] * F[3]
    result = s.simplify(original)
    required = expected(s, x)[1]
    assert result == required
    assert_same_symbols(result, required, original)


@pytest.mark.parametrize("outer", ["sinh", "cosh", "tanh", "coth", "sech", "csch"])
@pytest.mark.parametrize("composition", ["hyper", "trig_log"])
def test_nested_roundtrips_preserve_user_dummy_and_function_namespace(
    outer, composition
):
    x, y = s.Dummy("same_name"), s.Dummy("same_name")
    assert x != y
    p = s.Symbol("p", real=True)
    h = s.Function("h")
    inside = (
        s.sinh(x) + s.sin(p)
        if composition == "hyper"
        else s.log(h(x) + y) + s.sin(s.cosh(p))
    )
    original = getattr(s, outer)(inside)
    masked, back = fu.hyper_as_trig(original)
    restored = back(masked)
    assert restored == original
    assert restored.free_symbols == original.free_symbols
    assert restored.atoms(s.Dummy) == original.atoms(s.Dummy)
    if composition == "trig_log":
        assert restored.has(h(x))
        assert any(node.func is h for node in s.preorder_traversal(restored))


def test_master_odd_rotation_counterexample_keeps_safe_high_level_original():
    x, p = s.symbols("x p")
    original = s.sinh(x + s.I * p) * s.cosh(x - s.I * p)
    required = s.sinh(2 * x) / 2 + s.I * s.sin(2 * p) / 2
    wrong_master = s.sinh(2 * x) / 2 - s.I * s.sin(2 * p) / 2
    masked, back = fu.hyper_as_trig(original)
    result = back(fu.TR8(masked))
    assert result == required
    assert_same_symbols(result, required, original)
    assert s.trigsimp(original) == original  # safe 1.14/native source form
    for x_value, p_value in [
        (s.Rational(1), s.Rational(1, 5)),
        (s.Rational(-2, 3), s.Rational(2, 7)),
        (s.Rational(1, 3) + s.I / 4, s.Rational(1, 7) + s.I / 5),
    ]:
        with mp.workdps(90):
            values = {x: x_value, p: p_value}
            actual, untouched = numeric(result, values), numeric(original, values)
            assert abs(actual - untouched) < mp.mpf("1e-70") * (1 + abs(untouched))
            assert abs(numeric(wrong_master, values) - untouched) > mp.mpf("0.01")


def test_saved_restoration_closures_survive_nested_callbacks_and_exact_errors():
    x, y = s.Dummy("user"), s.Symbol("user")
    first = s.sinh(x) + s.sin(y)
    second = s.cosh(s.log(y) + s.sin(x))
    t1, back1 = fu.hyper_as_trig(first)
    t2, back2 = fu.hyper_as_trig(second)
    error = RuntimeError("abort during temporary-expression transformation")

    def fail_measure(value):
        assert back2(t2) == second
        raise error

    with pytest.raises(RuntimeError, match="abort during temporary-expression"):
        fu.fu(t1, measure=fail_measure)
    assert back1(t1) == first
    assert back2(t2) == second

    def nested_measure(value):
        t, back = fu.hyper_as_trig(s.sinh(y) + s.cos(x))
        assert back(t) == s.sinh(y) + s.cos(x)
        return value.count_ops()

    restored = back1(fu.fu(t1, measure=nested_measure))
    assert restored == first
    assert restored.free_symbols == {x, y}
    assert restored.atoms(s.Dummy) == {x}
