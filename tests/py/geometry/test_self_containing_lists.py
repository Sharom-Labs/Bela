"""A list that contains itself is an error, not the end of the process."""

import pytest
from sympy_bela.sympy import Circle, Point, Point2D, Polygon, postorder_traversal


def loop():
    items = []
    items.append(items)
    return items


@pytest.mark.parametrize(
    "call",
    [
        lambda items: Point(items),
        lambda items: Point([items]),
        lambda items: Point2D(items),
        lambda items: Circle((items,)),
        lambda items: Polygon((items,)),
        lambda items: list(postorder_traversal(items)),
    ],
)
def test_self_containing_list(call):
    with pytest.raises(RecursionError):
        call(loop())


def test_nested_sequences_still_work():
    assert Point([1, 2]) == Point(1, 2)
    assert list(postorder_traversal([[1], 2])) == [1, [1], 2, [[1], 2]]
