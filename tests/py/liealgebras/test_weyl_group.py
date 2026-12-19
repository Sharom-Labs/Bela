"""``WeylGroup`` edge cases beyond the full sweep in ``test_liealgebras.py``:
group-order precision and arguments, a reassigned ``cartan_type``, and the
deliberate corrections of SymPy's E reflections and G2 element orders."""

import importlib
import inspect
import signal
from types import SimpleNamespace

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def weyl(lib):
    return importlib.import_module(lib + ".liealgebras.weyl_group")


def test_group_order_signature():
    actual, reference = (weyl(lib).WeylGroup.group_order for lib in ("sympy_bela", "sympy"))
    assert inspect.signature(actual) == inspect.signature(reference)


@pytest.mark.parametrize(
    "kind", ["A1", "A3", "A1000", "B3", "C3", "D4", "E6", "E7", "E8", "F4", "G2"]
)
@pytest.mark.parametrize("precision", [15, 50, 100])
def test_group_order_values_and_precision(kind, precision):
    with mpmath.workdps(precision):
        actual, reference = (
            weyl(lib).WeylGroup(kind).group_order() for lib in ("sympy_bela", "sympy")
        )
        assert type(actual) is type(reference)
        assert actual == reference


@pytest.mark.parametrize("rank", [5, 6, 7, 8, 9])
def test_group_order_after_reassigned_cartan_type(rank):
    def run(lib):
        obj = weyl(lib).WeylGroup("A3")
        obj.cartan_type = SimpleNamespace(series="E", rank=lambda: rank)
        return obj.group_order()

    assert run("sympy_bela") == run("sympy")


def test_matrix_form_after_reassigned_cartan_type():
    group = weyl("sympy_bela").WeylGroup("A3")
    group.cartan_type = importlib.import_module(
        "sympy_bela.sympy.liealgebras.cartan_type"
    ).CartanType("G2")
    expected = weyl("sympy").WeylGroup("G2").matrix_form("r2")
    assert str(group.matrix_form("r2")) == str(expected)


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), ([1], {}), ([1, 2], {}), ([], {"unknown": 1})]
)
def test_group_order_binding_errors(args, kwargs):
    def run(lib):
        try:
            return weyl(lib).WeylGroup("A3").group_order(*args, **kwargs)
        except TypeError as error:
            return type(error).__name__, str(error)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("rank", [6, 7, 8])
def test_corrected_exceptional_reflection(rank):
    group = weyl("sympy_bela").WeylGroup(f"E{rank}")
    root = sympy_bela.Matrix([1, -1, -1, -1, -1, -1, -1, 1]) / 2
    expected = sympy_bela.eye(8) - 2 * root * root.T / (root.T * root)[0]
    reflection = group.matrix_form("r1")
    assert reflection == expected
    assert reflection.T * reflection == sympy_bela.eye(8)
    assert reflection * reflection == sympy_bela.eye(8)
    assert reflection * root == -root
    assert group.element_order("r1") == 2


def test_reference_correction_fails_closed_on_upstream_drift(monkeypatch):
    from tests.py.support.verified_sympy_bugs import corrected_weyl_matrix

    cls = weyl("sympy").WeylGroup
    root = sympy.Matrix([1, -1, -1, -1, -1, -1, -1, 1]) / 2
    fixed = sympy.eye(8) - 2 * root * root.T / root.dot(root)
    previous = cls.matrix_form(cls("E6"), "r1")
    monkeypatch.setattr(cls, "matrix_form", lambda self, word: fixed)
    with pytest.raises(AssertionError, match="upstream E reflection changed"):
        corrected_weyl_matrix(6, "r1", ("ok", str(previous)), str)


@pytest.mark.parametrize(
    ("word", "old", "fixed"),
    [
        ("r1*r1", 6.0, 1),
        ("r2*r2", 6.0, 1),
        ("r1*r1*r2*r1", 3.0, 6.0),
        ("r1*r1*r2*r1*r2*r1", 2.0, 3.0),
    ],
)
def test_g2_element_order_corrects_upstream_reduction(word, old, fixed):
    """SymPy loses the initial reduction of repeated generators (verified
    bug 30); the order is certified with exact matrix powers."""
    source = weyl("sympy").WeylGroup("G2")
    assert source.element_order(word) == old, "upstream bug 30 changed"
    matrix = source.matrix_form(word)
    assert matrix ** int(fixed) == sympy.eye(3)
    assert all(matrix**n != sympy.eye(3) for n in range(1, int(fixed)))
    result = weyl("sympy_bela").WeylGroup("G2").element_order(word)
    assert type(result) is type(fixed) and result == fixed


@pytest.mark.skipif(
    not hasattr(signal, "setitimer"), reason="requires interval signals"
)
def test_element_order_loop_is_interruptible(monkeypatch):
    def interrupted(signum, frame):
        raise TimeoutError("weyl interrupted")

    previous_handler = signal.getsignal(signal.SIGALRM)
    previous_timer = signal.getitimer(signal.ITIMER_REAL)
    try:
        signal.signal(signal.SIGALRM, interrupted)
        for lib in (sympy, sympy_bela):
            module = weyl(lib.__name__)

            class Caller:
                cartan_type = SimpleNamespace(rank=lambda: 1, series="A")
                matrix_form = staticmethod(lib.eye)

            with monkeypatch.context() as patch:
                # Powers of eye(2) never equal zeros(2): the loop never ends
                # by itself and must stay interruptible.
                patch.setattr(module, "eye", lib.zeros, raising=False)
                signal.setitimer(signal.ITIMER_REAL, 0.05)
                try:
                    with pytest.raises(TimeoutError, match="weyl interrupted"):
                        module.WeylGroup.element_order(Caller(), 2)
                finally:
                    signal.setitimer(signal.ITIMER_REAL, 0)
    finally:
        signal.signal(signal.SIGALRM, previous_handler)
        signal.setitimer(signal.ITIMER_REAL, *previous_timer)
