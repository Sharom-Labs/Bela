"""Control system queries match SymPy and honour genuine user overrides."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def control(lib):
    return importlib.import_module(lib.__name__ + ".physics.control.lti")


def state(lib, n=2):
    cls = control(lib).StateSpace
    if n == 1:
        return cls(
            lib.Matrix([[-1]]), lib.Matrix([[2]]), lib.Matrix([[3]]), lib.Matrix([[0]])
        )
    return cls(
        lib.Matrix([[-1, -2], [1, 0]]),
        lib.Matrix([[1], [0]]),
        lib.Matrix([[0, 1]]),
        lib.Matrix([[0]]),
    )


def test_queries_do_not_reenter_legacy_dispatch():
    tf = control(sympy_bela).TransferFunction(1, sympy_bela.Symbol("s") + 1, sympy_bela.Symbol("s"))
    assert str(tf.to_expr()) == "1/(s + 1)"
    assert tf.dc_gain() == 1
    assert tf.poles() == [-1]
    assert tf.zeros() == []
    assert str(tf.eval_frequency(0)) == "1/1"
    assert tf.is_stable() is True
    tfm = control(sympy_bela).TransferFunctionMatrix([[tf]])
    assert tfm.elem_poles() == [[[-1]]]
    assert tfm.elem_zeros() == [[[]]]

    def run(lib):
        ss = state(lib)
        return [
            str(getattr(ss, name)())
            for name in [
                "controllability_matrix",
                "controllable_subspace",
                "is_controllable",
                "observability_matrix",
                "observable_subspace",
                "is_observable",
            ]
        ]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "method,field", [("controllability_matrix", "B"), ("observability_matrix", "C")]
)
def test_one_state_query_returns_original_field(method, field):
    ss = state(sympy_bela, 1)
    assert getattr(ss, method)() == getattr(ss, field)


@pytest.mark.parametrize("observable", [False, True])
def test_genuine_matrix_query_override_and_result_protocols(observable):
    cls = control(sympy_bela).StateSpace
    marker = object()

    class Result:
        def rank(self):
            return 2

        def columnspace(self):
            return marker

    class UserState(cls):
        def controllability_matrix(self):
            return Result()

        observability_matrix = controllability_matrix

    original = state(sympy_bela)
    ss = UserState(*original.args)
    is_method = "is_observable" if observable else "is_controllable"
    subspace = "observable_subspace" if observable else "controllable_subspace"
    assert getattr(ss, is_method)() is True
    assert getattr(ss, subspace)() is marker


def test_tf_roots_preserve_primitive_integer_provenance():
    def run(lib):
        s = lib.Symbol("s")
        tf = control(lib).TransferFunction(s**2 - 1, (s - 1) ** 2, s)
        return [(str(x), type(x).__name__) for x in tf.zeros()], [
            (str(x), type(x).__name__) for x in tf.poles()
        ]

    assert run(sympy_bela) == run(sympy)


def test_frequency_queries_do_not_reenter_adapter_math():
    c = control(sympy_bela)
    plots = importlib.import_module("sympy_bela.physics.control.control_plots")
    s = sympy_bela.Symbol("s")
    tf = c.TransferFunction(1, s**2 + 2 * s + 2, s)
    assert c.gain_margin(tf) == sympy_bela.oo
    assert c.phase_margin(c.TransferFunction(2, s + 1, s)) == 120
    for name in ["nyquist_plot_expr", "nichols_plot_expr"]:
        x, y, w = getattr(plots, name)(tf)
        assert w.is_Dummy is True
        assert w.is_real is True
        assert w in x.free_symbols or w in y.free_symbols


def test_instance_query_override_shadows_native_class_descriptor():
    ss = state(sympy_bela)
    marker = object()

    class Result:
        def rank(self):
            return 1

        def columnspace(self):
            return marker

    ss.controllability_matrix = lambda: Result()
    assert ss.is_controllable() is False
    assert ss.controllable_subspace() is marker


def test_transfer_expand_removes_adapter_default():
    m = importlib.import_module("sympy_bela.physics.control.lti")
    s = sympy_bela.Symbol("s")
    tf = m.TransferFunction((s + 1) ** 2, s * (s + 2), s)
    assert tf.expand().num == s**2 + 2 * s + 1


def test_matrix_transforms_match_sympy():
    def run(lib):
        m = importlib.import_module(lib.__name__ + ".physics.control.lti")
        s = lib.Symbol("s")
        matrix = m.TransferFunctionMatrix(
            [[m.TransferFunction((s + 1) ** 2, s + 3, s), m.TransferFunction(1, s, s)]]
        )
        expanded = matrix.expand(mul=False)
        value = matrix.eval_frequency(lib.I)
        return str(expanded), str(value), type(value).__name__

    assert run(sympy_bela) == run(sympy)
