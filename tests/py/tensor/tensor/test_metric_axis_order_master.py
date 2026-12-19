"""#28240: metric contraction restores its slot, not a swap of two slots."""

from itertools import product

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.tensor.tensor import TensorHead, TensorIndexType, tensor_indices


@pytest.mark.parametrize("rank", [1, 2, 3, 4, 5])
@pytest.mark.parametrize("raise_index", [False, True])
@pytest.mark.parametrize("off_diagonal", [False, True])
def test_metric_contraction_preserves_every_other_axis(rank, raise_index, off_diagonal):
    index_type = TensorIndexType("space", dim=2)
    indices = tensor_indices(" ".join(f"slot{n}" for n in range(rank)), index_type)
    if rank == 1:
        indices = (indices,)
    tensor = TensorHead("data", [index_type] * rank)
    metric = s.Matrix([[2, 1], [1, 3]]) if off_diagonal else s.diag(1, -1)
    contraction = metric.inv() if raise_index else metric
    slots = list(product(range(2), repeat=rank))
    values = {
        slot: 1 + sum((axis + 2) ** 3 * value for axis, value in enumerate(slot))
        for slot in slots
    }
    array = s.Array([values[slot] for slot in slots]).reshape(*([2] * rank))
    supplied = tuple(-index for index in indices) if raise_index else indices
    for position in range(rank):
        requested = list(supplied)
        requested[position] = -requested[position]
        actual = tensor(*requested).replace_with_arrays(
            {tensor(*supplied): array, index_type: metric}
        )
        # Component definition: only the requested position is summed over.
        expected = []
        for slot in slots:
            expected.append(
                sum(
                    contraction[slot[position], k]
                    * values[slot[:position] + (k,) + slot[position + 1 :]]
                    for k in range(2)
                )
            )
        assert actual == s.Array(expected).reshape(*([2] * rank))


def test_distinct_index_types_and_unequal_axis_lengths():
    small = TensorIndexType("Small", dim=2)
    large = TensorIndexType("Large", dim=3)
    i, k = tensor_indices("i k", small)
    j, l = tensor_indices("j l", large)
    indices = (i, j, k, l)
    dimensions = (2, 3, 2, 3)
    tensor = TensorHead("rectangular", [small, large, small, large])
    metrics = {small: s.Matrix([[2, 1], [1, 3]]), large: s.diag(2, -1, 3)}
    slots = list(product(*(range(size) for size in dimensions)))
    values = dict(zip(slots, range(1, 37)))
    array = s.Array([values[slot] for slot in slots]).reshape(*dimensions)
    replacements = {tensor(*indices): array, **metrics}
    for position in range(4):
        requested = list(indices)
        requested[position] = -requested[position]
        metric = metrics[large if position % 2 else small]
        expected = [
            sum(
                metric[slot[position], contracted]
                * values[slot[:position] + (contracted,) + slot[position + 1 :]]
                for contracted in range(dimensions[position])
            )
            for slot in slots
        ]
        actual = tensor(*requested).replace_with_arrays(replacements)
        assert actual == s.Array(expected).reshape(*dimensions)
    # Two different metrics applied sequentially must preserve every slot.
    expected = [
        sum(
            metrics[large][slot[1], a]
            * metrics[large][slot[3], b]
            * values[(slot[0], a, slot[2], b)]
            for a in range(3)
            for b in range(3)
        )
        for slot in slots
    ]
    assert tensor(i, -j, k, -l).replace_with_arrays(replacements) == s.Array(
        expected
    ).reshape(*dimensions)


def test_original_rank_four_and_zero_contraction_assertions():
    index_type = TensorIndexType("L", dim=2)
    i, j, k, l = tensor_indices("i j k l", index_type)
    tensor = TensorHead("K", [index_type] * 4)
    vector = TensorHead("A", [index_type])
    replacements = {
        tensor(i, j, k, l): s.Array(range(1, 17)).reshape(2, 2, 2, 2),
        index_type: s.diag(1, -1),
    }
    assert tensor(i, j, k, -l).replace_with_arrays(replacements) == s.Array(
        [(n + 1) * (-1) ** n for n in range(16)]
    ).reshape(2, 2, 2, 2)
    replacements = {
        vector(i): [1, 2],
        tensor(i, j, k, l): s.Array([1] * 16).reshape(2, 2, 2, 2),
        index_type: s.diag(1, -1),
    }
    assert (tensor(i, j, -j, k) * vector(-i) * vector(-k))._extract_data(
        replacements
    ) == ([], 0)
