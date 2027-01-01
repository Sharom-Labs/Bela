"""Independent SymPy 1.14 elimination protocol comparisons."""

import ast
import importlib
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def describe(lib, v):
    if isinstance(v, (tuple, list)):
        return type(v).__name__, tuple(describe(lib, e) for e in v)
    if getattr(v, "is_Matrix", False):
        return type(v).__name__, v.shape, tuple(lib.srepr(e) for e in v)
    if hasattr(v, "args"):
        return lib.srepr(v)
    return repr(v)


def run(lib, data, shape, immutable, operation, mode, simp, last):
    # Each oracle evaluation is independent of earlier SymPy cache history.
    # LU's simplifier protocol uses object identity, not structural equality.
    if lib is sympy:
        from sympy.core.cache import clear_cache

        clear_cache()
        from sympy.core.random import seed

        seed(0)
    x, y = lib.symbols("x y")
    env = {
        "x": x,
        "y": y,
        "R": lib.Rational,
        "sqrt": lib.sqrt,
        "sin": lib.sin,
        "cos": lib.cos,
        "Abs": lib.Abs,
    }
    cls = lib.ImmutableMatrix if immutable else lib.Matrix
    a = cls(*shape, [eval(e, env) for e in data])
    before = describe(lib, a)
    error = RuntimeError("sentinel")

    def zero(e):
        if mode == "raise":
            raise error
        if mode == "unknown":
            return None
        if mode == "bool":
            return lib.S.true if e.is_zero else lib.S.false
        if mode == "int":
            return 1 if e.is_zero else 0
        if mode == "list":
            return []
        if mode == "symbol":
            return x
        if mode == "true":
            return True
        if mode == "assume":
            return True if e == x else e.is_zero
        if mode == "reenter":
            assert lib.Matrix([[1, 2], [2, 3]]).rank() == 2
        return e.is_zero

    def simplify(e):
        if simp == "raise":
            raise error
        return lib.expand(e)

    class Callable:
        def __call__(self, e):
            return simplify(e)

    class ZeroCallable:
        def __call__(self, e):
            return zero(e)

        def __repr__(self):
            return "ZeroCallable()"

    callback = (
        ZeroCallable() if mode == "object" else (None if mode == "none" else zero)
    )
    kwargs = {"iszerofunc": callback} if mode != "default" else {}
    simplifier = (
        simplify
        if simp in ("expand", "raise")
        else (Callable() if simp == "object" else simp == "true")
    )
    try:
        if operation == "ff":
            v = a.LUdecompositionFF()
        elif operation in ("rref", "echelon_form", "rank", "nullspace"):
            opts = dict(kwargs, simplify=simplifier)
            if operation == "rref":
                opts.update(normalize_last=last)
            if operation == "echelon_form":
                opts.update(with_pivots=True)
            v = getattr(a, operation)(**opts)
        elif operation in ("columnspace", "rowspace"):
            v = getattr(a, operation)(simplify=simplifier)
        elif operation.startswith("det-"):
            v = a.det(method=operation[4:], **kwargs)
        elif operation.startswith("eval-"):
            opts = dict(kwargs)
            if operation == "eval-lu" and simp == "expand":
                opts["simpfunc"] = simplify
            v = getattr(a, "_eval_det_" + operation[5:])(**opts)
        else:
            v = a.inv(method=operation[4:], **kwargs)
        result = "ok", describe(lib, v)
    except Exception as e:  # noqa: BLE001 - exact oracle protocol
        result = "error", type(e).__name__, e.args, e is error
    assert describe(lib, a) == before
    return result


MATRICES = [
    ((2, 2), ["0", "2", "3", "4"]),
    ((2, 2), ["x", "1", "x**2", "x"]),
    ((3, 3), ["x", "y", "0", "0", "x", "1", "y", "0", "1"]),
    ((2, 3), ["(x+1)**2-x**2-2*x-1", "x", "1", "0", "x", "2"]),
    ((2, 2), ["R(1,3)", "R(2,7)", "R(5,11)", "R(3,13)"]),
    ((2, 2), ["sqrt(2)", "1", "2", "sqrt(2)"]),
    ((2, 2), ["0.0", "1.0", "1.e-14", "2.0"]),
    ((0, 0), []),
    ((0, 3), []),
    ((3, 0), []),
    ((1, 1), ["0"]),
    ((1, 2), ["x", "1"]),
    ((3, 1), ["1", "2", "3"]),
]

MATRICES += [
    ((3, 3), ["1", "0", "2", "1", "0", "3", "0", "1", "4"]),
    ((3, 2), ["1", "0", "0", "1", "1", "1"]),
    ((2, 2), ["1", "2", "2", "4"]),
    ((3, 3), ["0"] * 9),
]

# Include full SCC and split-block determinant paths, plus uncertain verification.
POLICY_MATRICES = MATRICES[:7] + [
    (
        (4, 4),
        [
            "0",
            "2",
            "1",
            "3",
            "3",
            "1",
            "4",
            "2",
            "2",
            "3",
            "1",
            "1",
            "1",
            "1",
            "2",
            "4",
        ],
    ),
    (
        (4, 4),
        [
            "x",
            "1",
            "0",
            "0",
            "1",
            "0",
            "0",
            "0",
            "0",
            "0",
            "x",
            "1",
            "0",
            "0",
            "1",
            "0",
        ],
    ),
    ((1, 1), ["sqrt(x**2)-x"]),
]


ELIMINATION_OPERATIONS = [
    "ff",
    "rref",
    "echelon_form",
    "rank",
    "nullspace",
    "rowspace",
    "columnspace",
]
SIMPLIFY_OPERATIONS = ELIMINATION_OPERATIONS[1:]
SIMPLIFIERS = ["true", "expand", "raise", "object"]


@pytest.fixture(scope="module")
def elimination_references(stored_reference_store, request):
    cases = [
        (data, shape, immutable, operation, "default", "false", True)
        for shape, data in MATRICES
        for operation in ELIMINATION_OPERATIONS
        for immutable in (False, True)
    ]
    shape, data = MATRICES[3]
    cases.extend(
        (data, shape, True, operation, "unknown", simp, True)
        for simp in SIMPLIFIERS
        for operation in SIMPLIFY_OPERATIONS
    )
    answers = stored_reference_store.expected(
        "SymPy exact elimination structures and simplifier outcomes, preserving Python tuple types",
        {"cases": cases},
        lambda: [repr(run(sympy, *args)) for args in cases],
        test=request.node.nodeid,
    )
    return dict(zip(map(repr, cases), map(ast.literal_eval, answers), strict=True))


@pytest.mark.parametrize("immutable", [False, True])
@pytest.mark.parametrize("case", MATRICES)
@pytest.mark.parametrize("operation", ELIMINATION_OPERATIONS)
def test_elimination_structures(case, immutable, operation, elimination_references):
    shape, data = case
    args = data, shape, immutable, operation, "default", "false", True
    actual, expected = run(sympy_bela, *args), elimination_references[repr(args)]
    if operation == "ff" and actual != expected:
        # SymPy divides by a pivot that is zero but not written as `0`.
        x, y = sympy_bela.symbols("x y")
        entries = [
            sympy_bela.sympify(e, {"x": x, "y": y, "R": sympy_bela.Rational})
            for e in data
        ]
        matrix = sympy_bela.Matrix(*shape, entries)
        assert sympy_bela.expand(matrix[0, 0]).is_zero
        if all(sympy_bela.expand(e).is_zero for e in matrix[:, 0]):
            assert actual[:3] == ("error", "ValueError", ("Matrix is not full rank",))
        else:
            p, lower, d, u = matrix.LUdecompositionFF()
            assert p * matrix == lower * d.inv() * u
        return
    assert actual == expected


@pytest.mark.parametrize("case", POLICY_MATRICES)
@pytest.mark.parametrize(
    "operation",
    [
        "rref",
        "echelon_form",
        "rank",
        "nullspace",
        "inv-GE",
        "inv-LU",
        "inv-ADJ",
        "det-bareiss",
        "det-lu",
        "eval-bareiss",
        "eval-lu",
    ],
)
@pytest.mark.parametrize(
    "mode",
    [
        "unknown",
        "bool",
        "int",
        "list",
        "symbol",
        "true",
        "assume",
        "raise",
        "reenter",
        "object",
        "none",
    ],
)
def test_callback_protocol(case, operation, mode, stored_sympy_reference):
    shape, data = case
    args = data, shape, False, operation, mode, "expand", False
    actual = run(sympy_bela, *args)
    if case == ((1, 1), ["sqrt(x**2)-x"]) and operation in ("inv-LU", "inv-ADJ"):
        # The uncertain pivot is expensive for the oracle. Preserve tuple
        # structure, exception args and sentinel identity in the snapshot.
        expected = ast.literal_eval(
            stored_sympy_reference(
                "matrix inverse callback protocol: result or exception and sentinel identity",
                {
                    "shape": shape,
                    "matrix": data,
                    "operation": operation,
                    "zero_callback": mode,
                    "simplifier": "expand",
                    "immutable": False,
                },
                lambda: repr(run(sympy, *args)),
            )
        )
    else:
        expected = run(sympy, *args)
    if mode == "unknown" and operation == "inv-GE" and actual != expected:
        # Intentional difference: SymPy inverts a singular matrix, see
        # docs/known-differences/elimination-divides-by-zeros-in-another-form.md
        x, y = sympy.symbols("x y")
        entries = [
            sympy.sympify(e, {"x": x, "y": y, "R": sympy.Rational}) for e in data
        ]
        assert sympy.simplify(sympy.Matrix(*shape, entries).det()) == 0
        assert actual[:2] == ("error", "NonInvertibleMatrixError")
        return
    if mode == "unknown" and operation in ("det-lu", "eval-lu") and actual != expected:
        # SymPy divides by a zero that the test left open.
        assert expected in (("ok", "nan"), ("error", "ZeroDivisionError", (), False))
        lib = sympy_bela
        x, y = lib.symbols("x y")
        entries = [lib.sympify(e, {"x": x, "y": y, "R": lib.Rational}) for e in data]
        zero, wanted = (
            lambda e: None,
            lib.Matrix(*shape, entries).det(method="berkowitz"),
        )
        assert (
            abs(lib.Matrix(*shape, entries).det(method="lu", iszerofunc=zero) - wanted)
            < 1e-12
        )
        assert actual[0] == "ok" and actual[1] != "nan"
        return
    if case == ((1, 1), ["sqrt(x**2)-x"]) and operation in ("inv-LU", "inv-ADJ"):
        # SymPy asks the callback, since its equals can't decide whether the
        # determinant is zero. It isn't, for a negative x.
        assert mode not in ("symbol", "true", "raise", "none") or expected[0] == "error"
        assert actual[0] == "ok"
        x = sympy_bela.Symbol("x")
        matrix = sympy_bela.Matrix([[sympy_bela.sqrt(x**2) - x]])
        method = operation.removeprefix("inv-")
        assert matrix.inv(method=method) == matrix.applyfunc(lambda e: 1 / e)
        return
    assert actual == expected


@pytest.mark.parametrize("simp", SIMPLIFIERS)
@pytest.mark.parametrize("operation", SIMPLIFY_OPERATIONS)
def test_simplify_selection(simp, operation, elimination_references):
    shape, data = MATRICES[3]
    args = data, shape, True, operation, "unknown", simp, True
    assert run(sympy_bela, *args) == elimination_references[repr(args)]


def test_generated_exact_systems():
    rng = random.Random(82132)
    for _ in range(12):
        n = rng.randrange(1, 5)
        data = [
            f"R({rng.randrange(-5, 6)},{rng.randrange(1, 8)})" for _ in range(n * n)
        ]
        for operation in (
            "ff",
            "rref",
            "rank",
            "nullspace",
            "inv-GE",
            "inv-LU",
            "inv-ADJ",
            "det-bareiss",
            "det-lu",
        ):
            args = data, (n, n), False, operation, "default", "false", True
            assert run(sympy_bela, *args) == run(sympy, *args)


def system_workflow(lib, a_src, b_src, immutable, rhs_immutable):
    x, tau0 = lib.symbols("x tau0")
    ns = {"x": x, "tau0": tau0, "sqrt": lib.sqrt, "R": lib.Rational}
    cls = lib.ImmutableMatrix if immutable else lib.Matrix
    rhs_cls = lib.ImmutableMatrix if rhs_immutable else lib.Matrix
    a, b = cls(eval(a_src, ns)), rhs_cls(eval(b_src, ns))
    before = describe(lib, a), describe(lib, b)
    r, pivots = a.rref()
    basis = a.nullspace()
    assert a.rank() == len(pivots)
    assert len(basis) == a.cols - len(pivots)
    for v in basis:
        assert (a * v).applyfunc(lib.cancel) == lib.zeros(a.rows, 1)
    outcomes = []
    for method in ("gauss_jordan_solve", "solve"):
        try:
            if method == "gauss_jordan_solve":
                v = a.gauss_jordan_solve(b, freevar=True)
                assert (a * v[0] - b).applyfunc(lib.cancel) == lib.zeros(b.rows, b.cols)
                assert not (v[1].free_symbols & a.free_symbols)
            else:
                v = a.solve(b)
                assert (a * v - b).applyfunc(lib.cancel) == lib.zeros(b.rows, b.cols)
            outcomes.append(("ok", describe(lib, v)))
        except Exception as e:  # noqa: BLE001 - independent public errors
            outcomes.append(("error", type(e).__name__, e.args))
    assert before == (describe(lib, a), describe(lib, b))
    return describe(lib, (r, pivots, basis, a.rowspace(), a.columnspace())), outcomes


@pytest.mark.parametrize("immutable", [False, True])
@pytest.mark.parametrize("rhs_immutable", [False, True])
@pytest.mark.parametrize(
    "a,b",
    [
        ("[[1, 2, 3], [2, 4, 6]]", "[[1, 2], [2, 4]]"),
        ("[[1, 2], [2, 4]]", "[[1, 2], [3, 4]]"),
        ("[[sqrt(2), 1], [2, sqrt(2)]]", "[[1], [sqrt(2)]]"),
        ("[[x, 1], [x**2, x]]", "[[1], [x]]"),
        ("[[tau0, 1, 2], [2, 4, 4]]", "[[1], [2]]"),
        ("[[1, 0], [0, 1], [1, 1]]", "[[1, 2], [3, 4], [4, 6]]"),
    ],
)
def test_system_subspace_public_workflow(a, b, immutable, rhs_immutable):
    assert system_workflow(
        sympy_bela, a, b, immutable, rhs_immutable
    ) == system_workflow(sympy, a, b, immutable, rhs_immutable)


@pytest.mark.parametrize("method", ["GE", "LU", "ADJ"])
@pytest.mark.parametrize("immutable", [False, True])
@pytest.mark.parametrize("block", [False, True])
def test_block_inverse_predicate_workflow(method, immutable, block):
    def evaluate(lib):
        x = lib.Symbol("x")
        cls = lib.ImmutableMatrix if immutable else lib.Matrix
        a = cls([[x, 1, 0], [1, 0, 0], [0, 0, 3]])

        def zero(e):
            assert lib.Matrix([[1]]).det() == 1
            return e.is_zero

        before = describe(lib, a)
        inv = a.inv(method=method, iszerofunc=zero, try_block_diag=block)
        assert a * inv == lib.eye(3)
        assert describe(lib, a) == before
        return describe(lib, inv)

    assert evaluate(sympy_bela) == evaluate(sympy)


@pytest.mark.parametrize(
    "operation",
    [
        "ff",
        "rref",
        "echelon_form",
        "rank",
        "nullspace",
        "rowspace",
        "columnspace",
        "inv-GE",
        "inv-LU",
        "inv-ADJ",
    ],
)
def test_sparse_input_result_shells(operation):
    def evaluate(lib):
        sparse = importlib.import_module(
            lib.__name__ + ".matrices.sparse"
        ).MutableSparseMatrix
        x = lib.Symbol("x")
        a = sparse([[x, 1], [1, 0]])
        if operation == "ff":
            v = a.LUdecompositionFF()
            p, l, d, u = v
            assert p * a == l * d.inv() * u
        elif operation.startswith("inv-"):
            v = a.inv(method=operation[4:])
        else:
            v = getattr(a, operation)()
        return describe(lib, v)

    assert evaluate(sympy_bela) == evaluate(sympy)


def test_nontrivial_fraction_free_identity_and_precision():
    def evaluate(lib):
        a = lib.Matrix([[0, 2, 5, 3], [3, 3, 7, 4], [8, 4, 0, 2], [-2, 6, 3, 4]])
        p, l, d, u = a.LUdecompositionFF()
        assert p * a == l * d.inv() * u
        assert all(e.is_Integer for factor in (p, l, d, u) for e in factor)
        huge = lib.Matrix([[2**100 + 1, 2**101], [3**50, 7**40]])
        assert huge * huge.inv(method="GE") == lib.eye(2)
        return describe(lib, (p, l, d, u, huge.rref(), huge.det()))

    assert evaluate(sympy_bela) == evaluate(sympy)


@pytest.mark.parametrize("kind", ["truth", "eq", "none_equal"])
@pytest.mark.parametrize(
    "operation", ["rref", "rank", "echelon_form", "inv", "_eval_det_bareiss"]
)
def test_predicate_result_object_protocol(kind, operation):
    def evaluate(lib):
        x = lib.Symbol("x")
        a = lib.Matrix([[x, 1], [0, x]])
        error = ValueError("predicate result sentinel")

        class Result:
            def __bool__(self):
                if kind == "truth":
                    raise error
                return False

            def __eq__(self, value):
                if kind == "eq":
                    raise error
                return value is None if kind == "none_equal" else False

        def zero(e):
            return Result()

        try:
            v = getattr(a, operation)(iszerofunc=zero)
            outcome = "ok", describe(lib, v)
        except Exception as e:  # noqa: BLE001 - original exception instance
            outcome = "error", type(e).__name__, e.args, e is error
        return outcome

    actual = evaluate(sympy_bela)
    if kind == "none_equal" and operation in ("rref", "inv"):
        # What the test leaves open is decided: these are the results of the
        # default test. SymPy divides by 0 and has zoo and nan in them.
        lib = sympy_bela
        x = lib.Symbol("x")
        wanted = getattr(lib.Matrix([[x, 1], [0, x]]), operation)()
        assert actual == ("ok", describe(lib, wanted))
        return
    assert actual == evaluate(sympy)


def test_naive_lu_simplifier_callable_objects():
    def evaluate(lib):
        x = lib.Symbol("x")
        a = lib.Matrix([[(x + 1) ** 2 - x**2 - 2 * x - 1, 1], [x, 2]])

        class Simplifier:
            def __call__(self, e):
                return lib.expand(e)

        v = a._eval_det_lu(iszerofunc=lambda e: e.is_zero, simpfunc=Simplifier())
        return describe(lib, v)

    # The first pivot is zero for every x: SymPy divides by it and gives nan.
    assert evaluate(sympy) == "nan"
    x = sympy_bela.Symbol("x")
    assert evaluate(sympy_bela) == describe(sympy_bela, -x)


@pytest.mark.parametrize(
    "shape,rhs", [((0, 3), (0, 2)), ((3, 0), (3, 2)), ((0, 0), (0, 0))]
)
@pytest.mark.parametrize("immutable", [False, True])
def test_zero_sized_linear_systems(shape, rhs, immutable):
    def evaluate(lib):
        cls = lib.ImmutableMatrix if immutable else lib.Matrix
        a, b = cls.zeros(*shape), cls.zeros(*rhs)
        try:
            return "ok", describe(lib, a.gauss_jordan_solve(b, freevar=True))
        except Exception as e:  # noqa: BLE001 - exact error protocol
            return "error", type(e).__name__, e.args

    assert evaluate(sympy_bela) == evaluate(sympy)


@pytest.mark.parametrize("fact", ["zero", "nonzero", "positive"])
def test_assumed_pivots_and_specialized_rank(fact):
    def evaluate(lib):
        x = lib.Symbol("x", **{fact: True})
        a = lib.Matrix([[x, 1], [0, x]])
        rank = a.rank()
        assert rank == len(a.rref()[1])
        return describe(
            lib, (a.rref(), a.nullspace(), a.rowspace(), a.columnspace())
        ), rank

    assert evaluate(sympy_bela) == evaluate(sympy)


def test_generated_integer_consistent_and_inconsistent_systems():
    rng = random.Random(34815)
    for _ in range(6):
        a = [[rng.randrange(-5, 6) for _ in range(4)] for _ in range(2)]
        a.append([a[0][j] + 2 * a[1][j] for j in range(4)])
        x = [[rng.randrange(-3, 4) for _ in range(2)] for _ in range(4)]
        b = [[sum(row[j] * x[j][k] for j in range(4)) for k in range(2)] for row in a]
        for inconsistent in (False, True):
            if inconsistent:
                b[2][0] += 1
            args = repr(a), repr(b), False, True
            assert system_workflow(sympy_bela, *args) == system_workflow(sympy, *args)


def test_bounded_qq_fast_path_ignores_callbacks():
    def evaluate(lib):
        a = lib.Matrix(12, 16, lambda i, j: lib.Rational((i * 7 + j * 11) % 19, j + 1))

        def forbidden(e):
            raise AssertionError("QQ RREF must not call this policy")

        r, pivots = a.rref(
            iszerofunc=forbidden, simplify=forbidden, normalize_last=False
        )
        assert len(pivots) == 12
        return describe(lib, (r, pivots))

    assert evaluate(sympy_bela) == evaluate(sympy)
