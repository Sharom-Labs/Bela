"""Master #25150/#30132: a permutation follows all variable axes."""

from itertools import product

import pytest
from sympy_bela.sympy import Identity
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySymbol,
    PermuteDims,
    _array_tensor_product,
    _permute_dims,
)
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive


@pytest.mark.parametrize("rank", [0, 1, 2, 3, 4])
def test_permutation_gradient_preserves_variable_axes(rank):
    a = ArraySymbol("A", (2,) * rank)
    b = ArraySymbol("B", (2, 2))
    permutation = tuple(reversed(range(rank + 2)))
    expression = PermuteDims(_array_tensor_product(a, b), permutation)
    # Construct the identity derivative independently of array_derive, with
    # all variable coordinates preceding all output coordinates.
    identities = _array_tensor_product(*[Identity(2) for _ in range(rank)])
    identity_order = list(range(0, 2 * rank, 2)) + list(range(1, 2 * rank, 2))
    identity_gradient = _permute_dims(identities, identity_order)
    expected = _permute_dims(
        _array_tensor_product(identity_gradient, b),
        list(range(rank)) + [rank + i for i in permutation],
    )
    actual = array_derive(expression, a)
    assert actual == expected
    assert actual.shape == (2,) * (2 * rank + 2)
    explicit = actual.as_explicit()
    for coordinates in product(range(2), repeat=2 * rank + 2):
        variable = coordinates[:rank]
        original = tuple(reversed(coordinates[rank:]))
        value = b[original[-2:]] if variable == original[:rank] else 0
        assert explicit[coordinates] == value
