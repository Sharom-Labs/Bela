"""Retained domain representations, live dictionary cursors and errors."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr

TRACES = (
    (("set", (0, 0, 9)),),
    (("set", (0, 0, "1/2")),),
    (("set", (0, 0, 9)), ("set", (0, 0, "1/2"))),
    (("fill", ("x",)),),
    (("row_del", (0,)),),
    (("col_del", (0,)),),
    (("next", ()), ("set", (0, 1, 8))),
    (("next", ()), ("set", (1, 0, 8))),
    (("next", ()), ("set", (0, 1, 0))),
    (("next", ()), ("set", (1, 1, 0))),
    (("next", ()), ("fill", (0,))),
    (("next", ()), ("row_del", (0,))),
    (("next", ()), ("set", (0, 0, 0)), ("set", (0, 0, 7))),
    (("next", ()), ("set", (0, 1, 0)), ("set", (0, 1, 7))),
    (("next", ()), ("set", (1, 0, 0)), ("set", (1, 0, 7))),
    (("next", ()), ("row_swap", (0, 1))),
    (("next", ()), ("col_swap", (0, 1))),
    (("next", ()), ("set", (0, 1, "x"))),
    (("next", ()), ("set", (0, 1, "0.0"))),
    (("next", ()), ("set", (0, 1, False))),
    (("next", ()), ("set", (0, 1, None))),
)


@pytest.mark.parametrize("ctor", ["MutableDenseMatrix", "MutableSparseMatrix"])
@pytest.mark.parametrize(
    "data",
    [
        ((1, 2), (3, 4)),
        ((1, 2), (0, 0)),
        ((0, 0), (3, 4)),
        ((1, 0), (0, 4)),
        (("x", 2), (3, 4)),
        ((0, 0), (0, 0)),
    ],
)
@pytest.mark.parametrize("trace", TRACES)
@pytest.mark.parametrize("name", ["iter_values", "iter_items"])
def test_live_nonzero_iterators(ctor, data, trace, name):
    results = []
    for module in (sp, sr):

        def value(v, module=module):
            return module.sympify(v) if isinstance(v, str) else v

        matrix = getattr(module, ctor)([[value(v) for v in row] for row in data])
        iterator = getattr(matrix, name)()
        events = [type(iterator).__name__]
        assert iter(iterator) is iterator

        def advance(iterator=iterator):
            try:
                item = next(iterator)
                return ("item", str(item))
            except StopIteration:
                return ("end",)
            except Exception as error:  # noqa: BLE001 - oracle data
                return ("error", type(error).__name__, str(error))

        for operation, args in trace:
            if operation == "next":
                events.append(advance())
            else:
                try:
                    if operation == "set":
                        i, j, v = args
                        matrix[i, j] = value(v)
                    else:
                        getattr(matrix, operation)(*(value(v) for v in args))
                    events.append(("mutated",))
                except Exception as error:  # noqa: BLE001 - oracle data
                    events.append(("error", type(error).__name__, str(error)))
        events.extend(advance() for _ in range(7))
        events.append([(key, str(v)) for key, v in matrix.todok().items()])
        frozen = matrix.as_immutable()
        frozen_iterator = frozen.iter_values()
        events.append((type(frozen_iterator).__name__, list(map(str, frozen_iterator))))
        results.append(events)
    assert results[0] == results[1]


@pytest.mark.parametrize("size", [5, 6])
def test_live_iterator_follows_dictionary_growth_boundary(size):
    # Deleting a consumed key and inserting another compacts a full dictionary
    # but leaves a hole when the dictionary has room for another key.
    matrix = sr.Matrix([list(range(1, size + 1)) + [0]])
    values = matrix.iter_values()
    assert next(values) == 1
    matrix[0, 0] = 0
    matrix[0, size] = 99
    if size == 5:
        assert list(values) == [3, 4, 5, 99]
    else:
        assert [next(values) for _ in range(5)] == [2, 3, 4, 5, 6]
        with pytest.raises(RuntimeError, match="dictionary keys changed"):
            next(values)


def test_matrix_equality_preserves_callback_after_undecided_entry():
    class ComparisonFailed(Exception):
        pass

    class Entry(sr.Function):
        def equals(self, other, failing_expression=False):
            raise ComparisonFailed("second coefficient")

    x = sr.Symbol("x")
    f = sr.Function("f")
    first, other = f(x), f(2 * x)
    assert first.equals(other) is None
    with pytest.raises(ComparisonFailed, match="second coefficient"):
        sr.Matrix([[first, Entry(x)]]).equals(sr.Matrix([[other, 0]]))
