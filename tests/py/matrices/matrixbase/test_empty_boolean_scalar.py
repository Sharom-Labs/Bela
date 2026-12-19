"""Empty explicit matrices map no entries, so Boolean arithmetic never runs."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "matrix_class",
    ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"],
)
@pytest.mark.parametrize("shape", [(0, 0), (0, 3), (3, 0)])
@pytest.mark.parametrize("boolean", [False, True])
@pytest.mark.parametrize("reverse", [False, True])
def test_empty_boolean_scalar_preserves_shape_and_does_not_poison_next_call(
    matrix_class, shape, boolean, reverse
):
    def run(module):
        matrix = getattr(module, matrix_class)(*shape, [])
        result = boolean * matrix if reverse else matrix * boolean
        # The operation must not leave a deferred error for an unrelated API.
        assert tuple(map(str, module.symbols("fresh_u fresh_v"))) == (
            "fresh_u",
            "fresh_v",
        )
        return type(result).__name__, result.shape, module.srepr(result)

    assert run(sympy_bela) == run(sympy)
