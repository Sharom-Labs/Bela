"""C and Python divisor generators use the same owned native iterator."""

import itertools

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("n", [-120, -1, 0, 1, 12, 120, 2**100])
@pytest.mark.parametrize("proper", [False, True])
def test_divisor_order_and_types(n, proper):
    outputs = []
    for module in (sp, sr):
        values = module.divisors(n, generator=True, proper=proper)
        assert type(values).__name__ == "generator"
        assert iter(values) is values
        items = list(values)
        assert all(type(value) is int for value in items)
        assert list(values) == []
        assert module.divisors(n, proper=proper) == sorted(items)
        outputs.append(items)
    assert outputs[0] == outputs[1]


def test_billions_of_divisors_are_not_materialized():
    n = (2 * 3 * 5 * 7 * 11 * 13 * 17 * 19) ** 15
    for module in (sp, sr):
        values = module.divisors(n, generator=True)
        assert list(itertools.islice(values, 4)) == [1, 2, 4, 8]
        values.close()
        assert list(values) == []
