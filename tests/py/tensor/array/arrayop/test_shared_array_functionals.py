"""Array functionals (rank, tolist, applyfunc, diff, held derivatives,
tensorproduct) against live SymPy."""

import itertools

import pytest
import sympy as sp
import sympy_bela.sympy as sr

KINDS = [
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
]


def outcome(f):
    try:
        result = f()
        if hasattr(result, "shape"):
            shape = tuple(map(int, result.shape))
            if type(result).__name__ == "ArrayDerivative":
                return type(result).__name__, shape, str(result)
            cells = (
                [
                    str(result[index])
                    for index in itertools.product(*(range(n) for n in shape))
                ]
                if len(result)
                else []
            )
            return type(result).__name__, shape, cells
        if isinstance(result, list):
            return "list", str(result)
        return type(result).__name__, str(result)
    except Exception as error:  # noqa: BLE001 - compare public exception contracts
        return type(error).__name__, str(error)


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize("shape", [(), (0,), (0, 2), (2, 0), (2,), (1, 2)])
def test_rank_and_tolist(kind, shape):
    values = [1] if not shape else ([] if 0 in shape else [1, 2])
    reference = getattr(sp, kind)(values, shape)
    actual = getattr(sr, kind)(values, shape)
    for method in ("rank", "tolist"):
        expected = outcome(getattr(reference, method))
        assert outcome(getattr(actual, method)) == expected


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize("shape", [(), (0,), (0, 2), (2, 0), (2,)])
@pytest.mark.parametrize(
    "mode", ["identity", "plus_one", "false", "symbolic_false", "float_zero"]
)
def test_applyfunc(kind, shape, mode):
    def case(module):
        x = module.Symbol("x")
        data = [x] if not shape else ([] if 0 in shape else [x, 0])
        array = getattr(module, kind)(data, shape)
        functions = {
            "identity": lambda v: v,
            "plus_one": lambda v: v + 1,
            "false": lambda v: False,
            "symbolic_false": lambda v: module.false,
            "float_zero": lambda v: 0.0,
        }
        return outcome(lambda: array.applyfunc(functions[mode]))

    assert case(sr) == case(sp)


@pytest.mark.parametrize("kind", KINDS)
def test_rank_valueless_and_mapping_errors(kind):
    if kind.startswith("Immutable"):
        return
    actual = getattr(sr, kind)()
    reference = getattr(sp, kind)()
    assert actual.rank() == reference.rank() == 0
    for f in (lambda v: v, lambda v: v + 1):
        assert outcome(lambda f=f: actual.applyfunc(f)) == outcome(
            lambda f=f: reference.applyfunc(f)
        )


def test_mapping_raw_zero_probe_is_not_sympified():
    class UncoercibleZero:
        def __eq__(self, other):
            return other == 0

        def _sympy_(self):
            raise AssertionError("probe/filter must not be sympified")

    for module in (sp, sr):
        array = module.ImmutableSparseNDimArray({2: module.Symbol("x")}, (4,))
        result = array.applyfunc(lambda _: UncoercibleZero())
        assert result == module.ImmutableSparseNDimArray({}, (4,))


def test_callback_exception_identity_and_stop():
    error = RuntimeError("exact callback payload")
    array = sr.ImmutableDenseNDimArray([1, 2])
    calls = []

    def f(value):
        calls.append(value)
        raise error

    with pytest.raises(RuntimeError) as caught:
        array.applyfunc(f)
    assert caught.value is error
    assert calls == [sr.Integer(1)]


@pytest.mark.parametrize("kind", ["MutableSparseNDimArray", "ImmutableSparseNDimArray"])
@pytest.mark.parametrize("produced", [False, 0.0, None, "text"])
def test_sparse_second_result_retains_constructor_provenance(kind, produced):
    def case(module):
        array = getattr(module, kind)({1: module.Symbol("x")}, (3,))
        calls = 0

        def f(value):
            nonlocal calls
            if value == 0:
                return 0
            calls += 1
            return 1 if calls == 1 else produced

        result = array.applyfunc(f)
        value = result[1]
        if kind.startswith("Mutable"):
            assert value is produced
        if produced is None:
            assert value is None
            if kind.startswith("Immutable"):
                assert result.args[0][1] is None
        return (
            type(value).__name__,
            str(value),
            [type(v).__name__ for v in result.tolist()],
        )

    assert case(sr) == case(sp)


def test_sparse_callback_result_identity_is_owned():
    import gc
    import weakref

    class Token:
        pass

    token = Token()
    reference = weakref.ref(token)
    calls = 0

    def f(value, token=token):
        nonlocal calls
        if value == 0:
            return 0
        calls += 1
        return 1 if calls == 1 else token

    result = sr.MutableSparseNDimArray({1: sr.Symbol("x")}, (3,)).applyfunc(f)
    assert result[1] is token
    del f, token
    gc.collect()
    assert reference() is result[1]
    del result
    gc.collect()
    assert reference() is None


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize("shape", [(), (0,), (0, 2), (2, 0), (2,)])
@pytest.mark.parametrize(
    "mode",
    [
        "x",
        "none",
        "zero",
        "twice",
        "mixed",
        "negative",
        "invalid",
        "array",
        "sparse_array",
        "matrix",
        "held",
    ],
)
def test_shared_diff(kind, shape, mode):
    def case(module):
        x, y = module.symbols("x y")
        data = [x**2] if not shape else ([] if 0 in shape else [x**2, y])
        source = getattr(module, kind)(data, shape)
        variables = {
            "x": (x,),
            "none": (),
            "zero": (x, 0),
            "twice": ((x, 2),),
            "mixed": (x, y),
            "negative": (x, -1),
            "invalid": (x + y,),
            "array": (module.Array([x, y]),),
            "sparse_array": (module.ImmutableSparseNDimArray([x, y]),),
            "matrix": (module.ImmutableMatrix([x, y]),),
            "held": (x,),
        }[mode]
        kwargs = {"evaluate": False} if mode == "held" else {}
        return outcome(lambda: source.diff(*variables, **kwargs))

    assert case(sr) == case(sp)


@pytest.mark.parametrize("kind", KINDS)
def test_diff_zero_order_freezes_and_retains_immutable_identity(kind):
    x = sr.Symbol("x")
    source = getattr(sr, kind)([x], (1,))
    result = source.diff(x, 0)
    assert isinstance(result, (sr.ImmutableDenseNDimArray, sr.ImmutableSparseNDimArray))
    if kind.startswith("Immutable"):
        assert result is source
    else:
        source[0] = 7
        assert result[0] == x


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize("array_variable", [False, True])
def test_held_derivative_metadata_and_evaluation(kind, array_variable):
    def case(module):
        x, y = module.symbols("x y")
        source = getattr(module, kind)([x**2, y])
        variable = module.Array([x, y]) if array_variable else x
        held = source.diff(variable, evaluate=False)
        assert held.variable_count[0][1] == 1
        return (
            type(held).__name__,
            tuple(held.shape),
            type(held.expr).__name__,
            tuple(held.expr.shape),
            str(held),
            outcome(held.doit),
            outcome(lambda: held.doit(deep=False)),
            sorted(map(str, held.free_symbols)),
        )

    assert case(sr) == case(sp)


def test_symbolic_derivative_count_stays_owned_and_held():
    def case(module):
        x, n = module.symbols("x n")
        held = module.Array([x**2]).diff((x, n))
        return (
            str(held),
            tuple(held.shape),
            str(held.doit()),
            sorted(map(str, held.free_symbols)),
        )

    assert case(sr) == case(sp)


@pytest.mark.parametrize("kind", KINDS)
def test_none_cell_diff_errors_preserve_protocol(kind):
    def case(module):
        x = module.Symbol("x")

        def run():
            source = getattr(module, kind)([x]).applyfunc(lambda value: None)
            return source.diff(x)

        return outcome(run)

    assert case(sr) == case(sp)


@pytest.mark.parametrize("kind", KINDS)
def test_held_derivative_reconstruction_pickle_and_scope(kind):
    import pickle

    from sympy_bela.sympy.tensor.array.array_derivatives import ArrayDerivative

    x, z = sr.symbols("held_x held_z")
    array = getattr(sr, kind)([x**2, x], (2,))
    held = array.diff(z, evaluate=False)
    assert held.free_symbols == {x}
    assert held.func(*held.args) == held
    assert hash(held.func(*held.args)) == hash(held)
    assert ArrayDerivative(held.expr, z) == held
    assert pickle.loads(pickle.dumps(held)) == held
    assert held.doit() == sr.Array([0, 0])
    assert type(held.doit()) is type(array.as_immutable())


def _signature(value):
    if isinstance(value, (list, tuple)):
        return type(value).__name__, tuple(_signature(v) for v in value)
    return type(value).__name__, str(value)


def _tensorproduct_cases(m):
    from importlib import import_module

    expressions = import_module(
        m.__name__ + ".tensor.array.expressions.array_expressions"
    )
    return [
        (),
        (3,),
        (None,),
        ("text",),
        (2, 3),
        (2.5, 4),
        (m.Symbol("x"), 2),
        ([1, 2],),
        ([[1, 2], [3, 4]], [m.Symbol("x"), m.Symbol("y")]),
        ([1, 2], [3, 4], [5, 6]),
        (m.Matrix([[1, 2]]), [3, 4]),
        (m.MutableDenseNDimArray([1, 2]), 3),
        (3, m.MutableSparseNDimArray({1: 2}, (2,))),
        (
            m.ImmutableSparseNDimArray({1: 2}, (2,)),
            m.MutableSparseNDimArray({0: 3}, (2,)),
        ),
        (m.MutableDenseNDimArray([1, 2]), m.MutableSparseNDimArray({0: 3}, (2,))),
        (m.Array(2), m.Array(3)),
        ([], [1]),
        (expressions.ArraySymbol("A", (2,)),),
        (expressions.ArraySymbol("A", (2,)), expressions.ArraySymbol("B", (3,))),
        (m.MatrixSymbol("M", 2, 2), m.MatrixSymbol("N", 2, 2)),
    ]


@pytest.mark.parametrize("number", range(20))
def test_tensorproduct_scalar_array_matrix_and_symbolic_results(number):
    expected = sp.tensorproduct(*_tensorproduct_cases(sp)[number])
    actual = sr.tensorproduct(*_tensorproduct_cases(sr)[number])
    assert _signature(actual) == _signature(expected)
    if hasattr(expected, "shape"):
        assert actual.shape == expected.shape


def test_tensorproduct_of_a_single_array_or_scalar_is_itself():
    for value in [
        sr.Symbol("x"),
        sr.MutableDenseNDimArray([1, 2]),
        sr.MutableSparseNDimArray({0: 1}, (2,)),
    ]:
        assert sr.tensorproduct(value) is value
