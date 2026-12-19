"""``normalize`` and ``slice_of_slice`` (``matrices.expressions.slice``)
against SymPy: results, result types and error parity."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.matrices.expressions.slice import normalize as reference_normalize
from sympy.matrices.expressions.slice import slice_of_slice as reference
from sympy_bela.sympy.matrices.expressions.slice import normalize as native_normalize
from sympy_bela.sympy.matrices.expressions.slice import slice_of_slice as native


def observe(operation):
    try:
        return ("ok", repr(operation()))
    except (TypeError, ValueError, IndexError) as error:
        return (type(error).__name__, str(error))


def test_normalize_symbolic_size():
    assert native_normalize((0, 5, 1), sympy_bela.Symbol("n")) == (0, 5, 1)


@pytest.mark.parametrize(
    "value", [slice(None), slice(-3, -1), slice(5, 0, -1), slice(0, 0)]
)
def test_normalize_slice_values(value):
    def run(op):
        try:
            return op(value, 10)
        except IndexError as error:
            return type(error).__name__, str(error)

    assert run(native_normalize) == run(reference_normalize)


@pytest.mark.parametrize(
    "left",
    [
        (0, 10, 1),
        (1, 30, 2),
        (10, 0, -1),
        (False, 10, True),
        (0.5, 10.0, 1.5),
        (10**50, 10**55, 3),
        (),
        (0,),
        (0, 1),
        (0, 1, 2, 3),
        None,
    ],
)
@pytest.mark.parametrize("right", [(2, 5, 1), (2, 20, 1), (2, 5, -1), (0, 1), None])
def test_composition(left, right):
    assert observe(lambda: native(left, right)) == observe(
        lambda: reference(left, right)
    )


def test_symbolic_integer_results_keep_their_type():
    def run(library, operation):
        result = operation(
            tuple(map(library.Integer, (1, 30, 2))),
            tuple(map(library.Integer, (2, 5, 3))),
        )
        return tuple((type(value).__name__, str(value)) for value in result)

    assert run(sympy_bela, native) == run(sympy, reference)


@pytest.mark.parametrize("mode", ["raises", "disabled", "missing", "list"])
def test_unpacking_protocol_errors(mode):
    class Raises:
        def __iter__(self):
            raise TypeError("provided iterator error")

    class Disabled:
        __iter__ = None

    value = {
        "raises": Raises(),
        "disabled": Disabled(),
        "missing": object(),
        "list": [object(), object(), object(), object()],
    }[mode]
    assert observe(lambda: native(value, (2, 5, 1))) == observe(
        lambda: reference(value, (2, 5, 1))
    )
