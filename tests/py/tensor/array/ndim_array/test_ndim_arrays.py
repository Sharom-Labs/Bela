"""N-dimensional arrays against live SymPy: construction, indexing, arithmetic,
mutation, derivatives, printing and pickling."""

import copy
import itertools
import pickle
import random

import pytest
import sympy as sp
import sympy_bela.sympy as sr

FAMILIES = [
    "ImmutableDenseNDimArray",
    "MutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableSparseNDimArray",
]


def signature(a):
    if hasattr(a, "shape"):
        shape = tuple(map(int, a.shape))
        values = [str(a[i]) for i in itertools.product(*[range(n) for n in shape])]
        return type(a).__name__, shape, values
    return str(a)


@pytest.mark.parametrize("name", FAMILIES)
def test_construction_indexing(name):
    rng = random.Random(7301)
    for shape in [(), (0,), (2, 0, 3), (2, 3), (2, 2, 3), (1, 3, 2, 1)]:
        n = 1
        for axis in shape:
            n *= axis
        values = [rng.randrange(-4, 5) for _ in range(n)]
        a, b = [getattr(m, name)(values, shape) for m in (sr, sp)]
        assert signature(a) == signature(b)
        assert [signature(x) for x in a] == [signature(x) for x in b]
        assert len(a) == len(b)
        assert signature(pickle.loads(pickle.dumps(a))) == signature(b)
        assert signature(copy.copy(a)) == signature(b)
        if not shape:
            assert a[()] == sr.sympify(b[()])
            continue
        for idx in itertools.product(*[range(s) for s in shape]):
            assert str(a[idx]) == str(b[idx])
        for idx in [slice(None), slice(None, None, -1), (slice(None),) * len(shape)]:
            assert signature(a[idx]) == signature(b[idx])
    for data, shape in [([[1], [2, 3]], None), ([0], (0,)), ([], ())]:
        errors = []
        for m in (sr, sp):
            try:
                getattr(m, name)(data, shape)
            except ValueError as e:
                errors.append(type(e).__name__)
        assert errors[0] == "ValueError"
        if name.startswith("Immutable") or shape is None:
            assert len(errors) == 2
            assert errors[0] == errors[1]
    # Upstream accepts inconsistent positive-size metadata; native storage rejects it.
    for data, shape in [([1, 2], (3,)), ([1], (-1,))]:
        with pytest.raises(ValueError):
            getattr(sr, name)(data, shape)


@pytest.mark.parametrize("left,right", list(itertools.product(FAMILIES, repeat=2)))
def test_arithmetic_promotion(left, right):
    for op in [
        lambda a, b: a + b,
        lambda a, b: a - b,
        lambda a, b: sr.tensorproduct(a, b),
    ]:
        # Tensor product uses each library separately below.
        if op.__code__.co_names and "tensorproduct" in op.__code__.co_names:
            continue
        results = []
        for m in (sr, sp):
            a = getattr(m, left)([[0, 2], [3, 0]])
            b = getattr(m, right)([[1, 0], [0, 4]])
            results.append(signature(op(a, b)))
        assert results[0] == results[1]
    results = []
    for m in (sr, sp):
        a = getattr(m, left)([[0, 2], [3, 0]])
        b = getattr(m, right)([[1, 0], [0, 4]])
        results.append(signature(m.tensorproduct(a, b)))
    assert results[0] == results[1]


@pytest.mark.parametrize("name", FAMILIES)
def test_callbacks_and_connected(name):
    results = []
    for m in (sr, sp):
        x, y = m.symbols("x y")
        a = getattr(m, name)([[x * x, 0], [x * y, y]])
        p = m.tensorproduct(a.as_immutable(), [1, x])
        q = m.tensorcontraction(p, (0, 1))
        d = m.derive_by_array(q, [x, y])
        matrix = d.tomatrix()
        results.append((signature(p), signature(q), signature(d), str(matrix)))
        assert str(m.Indexed(a.as_immutable(), 0, 0)) == str(x * x)
    assert results[0] == results[1]
    a = getattr(sr, name)([1, 2])
    exception = RuntimeError("original callback instance")

    def fail(e):
        raise exception

    with pytest.raises(RuntimeError) as caught:
        a.applyfunc(fail)
    assert caught.value is exception
    seen = []
    a.applyfunc(lambda e: seen.append(e) or sr.Array([e])[0])
    expected = []
    getattr(sp, name)([1, 2]).applyfunc(lambda e: expected.append(e) or e)
    assert [str(e) for e in seen] == [str(e) for e in expected]


@pytest.mark.parametrize("name", FAMILIES[1::2])
def test_mutation_aliasing(name):
    for m in (sr, sp):
        a = getattr(m, name)(range(12), (3, 4))
        b = getattr(m, name)(a)
        immutable = a.as_immutable()
        a[1, 1:3] = [90, 91]
        assert a[1, 1] == 90
        assert b[1, 1] == immutable[1, 1] == 5
        a[:, 0] = [0, 0, 0]
        assert a[:, 0].tolist() == [0, 0, 0]
        with pytest.raises(TypeError):
            hash(a)
        assert not isinstance(a, m.Basic)


@pytest.mark.parametrize("name", FAMILIES)
def test_axes_order_and_empty(name):
    results = []
    for m in (sr, sp):
        a = getattr(m, name)(range(48), (2, 3, 2, 4))
        results.append(
            (
                signature(m.tensorcontraction(a, (0, 2))),
                signature(m.tensordiagonal(a, (0, 2))),
                signature(m.permutedims(a, (3, 1, 0, 2))),
            )
        )
        for groups in [((0, 0),), ((0, 1),), ((4, 0),), ((0, 2), (2, 0))]:
            with pytest.raises((ValueError, IndexError)):
                m.tensorcontraction(a, *groups)
    assert results[0] == results[1]


def test_noncommutative_order():
    results = []
    for m in (sr, sp):
        x, y = m.symbols("x y", commutative=False)
        a = m.Array([x, y])
        results.append(
            (signature(a * y), signature(y * a), signature(m.tensorproduct(a, a)))
        )
    assert results[0] == results[1]


def test_sparse_scale():
    for m in (sr, sp):
        a = m.ImmutableSparseNDimArray({9: 2}, (100000, 200000))
        assert len(a) == 20000000000
        assert (a * 0)._sparse_array == {}
        assert (a * 3)[0, 9] == 6
        assert m.tensorproduct(a, a)[0, 9, 0, 9] == 4


@pytest.mark.parametrize("name", FAMILIES)
def test_scalar_classes_and_structure(name):
    results = []
    for m in (sr, sp):
        x = m.Symbol("x")
        a = getattr(m, name)([x, 0])
        results.append(
            [
                signature(m.tensorproduct(a)),
                signature(m.tensorproduct(2, a)),
                signature(m.tensorproduct(a, 2)),
                signature(m.derive_by_array(a, x)),
                signature(m.derive_by_array(a, [x])),
                signature(m.tensorproduct(a, m.Array([]))),
            ]
        )
        immutable = a.as_immutable()
        assert immutable == immutable.func(*immutable.args)
        assert pickle.loads(pickle.dumps(immutable)) == immutable
        assert hash(immutable) == hash(pickle.loads(pickle.dumps(immutable)))
        assert immutable.subs(x, 3) == getattr(m, name)([3, 0])
    assert results[0] == results[1]


def test_reference_empty_and_rankzero_tolist():
    # Batch 4 explicitly shares the reference's value/error contract through
    # Python and C. This replaces the old Python-only rank-zero/empty correction;
    # compare live outcomes, including errors, rather than silently retaining a
    # different protocol in one adapter.
    def outcome(module, name, data, shape):
        try:
            return ("value", getattr(module, name)(data, shape).tolist())
        except (IndexError, ZeroDivisionError) as error:
            return (type(error).__name__, str(error))

    for name in FAMILIES:
        for data, shape in [(3, None), ([], (2, 0, 3)), ([], (0, 3))]:
            assert outcome(sr, name, data, shape) == outcome(sp, name, data, shape)


@pytest.mark.parametrize("left,right", list(itertools.product(FAMILIES, repeat=2)))
def test_derivative_family_classes(left, right):
    out = []
    for m in (sr, sp):
        x, y = m.symbols("x y")
        a = getattr(m, left)([x * y, x * x])
        variables = getattr(m, right)([x, y])
        if m is sp and "Sparse" in right:
            # Upstream dense conversion of sparse variables incorrectly reads keys.
            with pytest.raises(ValueError, match="cannot derive by this array"):
                m.derive_by_array(a, variables)
            variables = m.Array([x, y])
        out.append(
            (
                signature(a.diff(x)),
                signature(m.derive_by_array(a, variables)),
                signature(m.derive_by_array(x * y, variables)),
            )
        )
    assert out[0] == out[1]


@pytest.mark.parametrize("name", FAMILIES)
def test_deferred_explicit_derivatives(name):
    out = []
    for m in (sr, sp):
        x, y = m.symbols("x y")
        a = getattr(m, name)([[x * y, x * x]])
        d = a.diff(x, evaluate=False)
        out.append((type(d).__name__, tuple(d.shape), signature(d.doit())))
    assert out[0] == out[1]


@pytest.mark.parametrize("name", FAMILIES)
def test_args_and_printing(name):
    results = []
    for m in (sr, sp):
        x, y = m.symbols("x y")
        a = getattr(m, name)([[x, 0], [y, 3]]).as_immutable()
        results.append(
            (str(a.args), str(a), m.srepr(a), sorted(str(s) for s in a.free_symbols))
        )
    assert results[0] == results[1]


@pytest.mark.parametrize("name", FAMILIES)
def test_variables_refusals_and_symbols(name):
    for m in (sr, sp):
        x, y = m.symbols("x y")
        a = getattr(m, name)([x * y, x * x])
        assert a.free_symbols == {x, y}
        with pytest.raises(ValueError):
            m.derive_by_array(a, getattr(m, name)([x, 0]))


@pytest.mark.parametrize("family", FAMILIES)
@pytest.mark.parametrize("data", [[], [1, 2, 3]])
def test_direct_length_value_type(family, data):
    expected = getattr(sp, family)(data).__len__()
    actual = getattr(sr, family)(data).__len__()
    assert str(expected) == str(actual)
    assert isinstance(expected, sp.Integer) == isinstance(actual, sr.Integer)
    assert isinstance(expected, int) == isinstance(actual, int)
    assert len(getattr(sr, family)(data)) == len(getattr(sp, family)(data))


@pytest.mark.parametrize(
    "family", ["ImmutableDenseNDimArray", "ImmutableSparseNDimArray"]
)
@pytest.mark.parametrize("form", ["single", "pair", "extra"])
def test_symbolic_array_index_rank_is_not_forced(family, form):
    results = []
    for module in (sp, sr):
        array = getattr(module, family)([[1, 2], [3, 4]])
        x = module.Symbol("x")
        key = {"single": x, "pair": (x, 0), "extra": (x, 0, 0)}[form]
        results.append(module.srepr(array[key]))
    assert results[0] == results[1]
