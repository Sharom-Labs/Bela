"""The characteristic curves of ``physics.biomechanics.curve`` against
SymPy: ``doit`` (deep, shallow, unevaluated), every partial derivative,
``with_defaults``, ``inverse``, evalf, LaTeX and code printing."""

from importlib import import_module

import code_printer_adoptions
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from reference_outcome import expected_outcome

CURVES = {
    "TendonForceLengthDeGroote2016": 4,
    "TendonForceLengthInverseDeGroote2016": 4,
    "FiberForceLengthPassiveDeGroote2016": 2,
    "FiberForceLengthPassiveInverseDeGroote2016": 2,
    "FiberForceLengthActiveDeGroote2016": 12,
    "FiberForceVelocityDeGroote2016": 4,
    "FiberForceVelocityInverseDeGroote2016": 4,
}


def describe(M, name):
    curve = import_module(M.__name__ + ".physics.biomechanics.curve")
    cls = getattr(curve, name)
    n = CURVES[name]
    x = M.Symbol("x")
    cs = M.symbols(f"c0:{n}")
    f = cls(x, *cs)
    out = [str(f), M.srepr(f.doit()), M.srepr(f.doit(evaluate=False))]
    out.append(M.srepr(cls(M.sin(x) + M.Derivative(x, x), *cs).doit(deep=False)))
    out.append(M.srepr(cls(M.Derivative(x**2, x), *cs).doit()))
    for c in (x, *cs):
        out.append(M.srepr(f.diff(c)))
    try:
        f.fdiff(n + 2)
    except Exception as e:  # noqa: BLE001 - compare the error
        out.append(type(e).__name__)
    d = cls.with_defaults(x)
    out += [M.srepr(d), M.srepr(d.subs(x, M.Rational(11, 10)).evalf())]
    inverse = getattr(f, "inverse", None)
    out.append(inverse and getattr(inverse(), "__name__", None))
    out.append(M.latex(f))
    out.append(M.latex(f.doit()))
    printing = import_module(M.__name__ + ".printing")
    out += [
        printing.ccode(d),
        printing.pycode(d),
        printing.fcode(d),
        printing.octave_code(d),
    ]
    out.append(printing.pycode(d.diff(x)))
    return repr(out)


def describe_safe(M, name):
    try:
        return describe(M, name)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("name", sorted(CURVES))
def test_curve_same_as_sympy(name, sympy_reference):
    expected = expected_outcome(
        sympy_reference,
        ("mod-codegen-30428", code_printer_adoptions.DIGEST, name),
        lambda: code_printer_adoptions.expected_biomechanics(
            name, describe_safe(sympy, name)
        ),
    )
    assert describe_safe(sympy_bela, name) == expected


def abstract(M):
    curve = import_module(M.__name__ + ".physics.biomechanics.curve")
    try:
        curve.CharacteristicCurveFunction(M.Symbol("x"))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return "no error"


def test_abstract_curve_same_as_sympy(sympy_reference):
    expected = expected_outcome(
        sympy_reference, "abstract curve", lambda: abstract(sympy)
    )
    assert abstract(sympy_bela) == expected


def curve_class(lib, name):
    return getattr(import_module(lib + ".physics.biomechanics.curve"), name)


def outcome(function):
    try:
        return function()
    except Exception as error:  # noqa: BLE001 - compare the error
        return type(error).__name__, str(error)


@pytest.mark.parametrize("name", sorted(CURVES))
@pytest.mark.parametrize("evaluate", [False, True])
def test_shallow_doit_copy_pickle_and_inputs_unchanged(name, evaluate):
    import copy
    import pickle

    def run(lib):
        root = import_compat(lib)
        obj = curve_class(lib, name)(
            root.Symbol("x"), *root.symbols("c0:" + str(CURVES[name]))
        )
        before = root.srepr(obj)
        result = obj.doit(deep=False, evaluate=evaluate)
        assert root.srepr(obj) == before
        duplicates = [copy.copy(result), copy.deepcopy(result)]
        pickled = [
            outcome(
                lambda protocol=protocol: root.srepr(
                    pickle.loads(pickle.dumps(result, protocol))
                )
            )
            for protocol in range(6)
        ]
        return root.srepr(result), [root.srepr(item) for item in duplicates], pickled

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", sorted(CURVES))
def test_symbol_subclass_argument_methods_are_not_projected_away(name):
    from types import SimpleNamespace

    def run(lib):
        root = import_compat(lib)
        method = curve_class(lib, name).doit
        events = []

        class Leaf(root.Symbol):
            def doit(self, **kwargs):
                events.append(str(self))
                return root.Symbol("done_" + str(self))

        args = [Leaf("x"), *(Leaf("c" + str(i)) for i in range(CURVES[name]))]
        result = method(SimpleNamespace(args=args), deep=True)
        return root.srepr(result), events

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", sorted(CURVES))
def test_eval_does_not_evaluate(name):
    args = ["not sympifiable"] * (CURVES[name] + 1)
    assert curve_class("sympy", name).eval(*args) is None
    assert curve_class("sympy_bela", name).eval(*args) is None


@pytest.mark.parametrize("args", [(), (1,), (1, 2)])
def test_abstract_curve_arity_errors(args):
    def run(lib):
        cls = curve_class(lib, "CharacteristicCurveFunction")
        return outcome(lambda: ("value", cls(*args)))

    assert run("sympy_bela") == run("sympy")


def test_with_defaults_curve_copy_and_pickle():
    import copy
    import pickle

    def run(lib):
        math = import_compat(lib)
        value = curve_class(lib, "TendonForceLengthDeGroote2016").with_defaults(
            math.Symbol("x")
        )
        copies = [copy.copy(value), copy.deepcopy(value)]
        errors = [
            outcome(lambda p=p: ("value", pickle.dumps(value, protocol=p)))
            for p in range(2)
        ]
        copies += [pickle.loads(pickle.dumps(value, protocol=p)) for p in range(2, 6)]
        assert all(v == value and type(v) is type(value) for v in copies)
        return str(value), [str(v) for v in copies], errors

    assert run("sympy_bela") == run("sympy")


INVERSE_PAIRS = [
    ("TendonForceLengthDeGroote2016", "TendonForceLengthInverseDeGroote2016"),
    (
        "FiberForceLengthPassiveDeGroote2016",
        "FiberForceLengthPassiveInverseDeGroote2016",
    ),
    ("FiberForceVelocityDeGroote2016", "FiberForceVelocityInverseDeGroote2016"),
]


@pytest.mark.parametrize("forward,backward", INVERSE_PAIRS)
@pytest.mark.parametrize("reverse", [False, True])
def test_inverse_pairs(forward, backward, reverse):
    name, target = (backward, forward) if reverse else (forward, backward)
    curve = import_module("sympy_bela.sympy.physics.biomechanics.curve")
    cls = getattr(curve, name)
    value = cls.with_defaults(sympy_bela.Symbol("x"))
    assert value.inverse() is getattr(curve, target)
    source = import_module("sympy.physics.biomechanics.curve")
    assert value.inverse().__name__ == getattr(source, name).inverse(None).__name__


def test_inherited_inverse():
    curve = import_module("sympy_bela.sympy.physics.biomechanics.curve")

    class Custom(curve.TendonForceLengthDeGroote2016):
        pass

    assert (
        Custom.with_defaults(sympy_bela.Symbol("x")).inverse()
        is curve.TendonForceLengthInverseDeGroote2016
    )
