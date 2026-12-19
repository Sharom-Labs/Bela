"""DDM/SDM representations (``polys.matrices.ddm``/``sdm``) against SymPy:
construction, reads, copies, slices and method results."""

import copy
import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


@pytest.mark.parametrize("kind", ["DDM", "SDM"])
def test_getitem_preserves_raw_coefficient_and_ignores_other_cells(kind):
    for library in ("sympy", "sympy_bela"):
        s = import_compat(library)
        cls = getattr(
            importlib.import_module(f"{library}.polys.matrices.{kind.lower()}"), kind
        )
        sentinel = object()
        cells = (
            [[sentinel, object()]] if kind == "DDM" else {0: {0: sentinel, 1: object()}}
        )
        matrix = cls(cells, (1, 2), s.QQ)
        assert matrix.getitem(0, 0) is sentinel
        assert matrix.getitem(-1, -2) is sentinel
        method = matrix.to_ddm if kind == "DDM" else matrix.to_sdm
        assert method() is matrix
        with pytest.raises(IndexError):
            matrix.getitem(1, 0)


def test_sparse_zeros_does_not_allocate_dense_storage():
    from sympy_bela.sympy import QQ
    from sympy_bela.sympy.polys.matrices.sdm import SDM

    matrix = SDM.zeros((1_000_000, 1_000_000), QQ)
    assert matrix.shape == (1_000_000, 1_000_000)
    assert matrix.nnz() == 0
    assert matrix.getitem(-1, -1) == QQ.zero


@pytest.mark.parametrize("kind", ["DDM", "SDM"])
def test_sparse_missing_entry_and_dense_read_see_mutations(kind):
    for library in ("sympy", "sympy_bela"):
        s = import_compat(library)
        cls = getattr(
            importlib.import_module(f"{library}.polys.matrices.{kind.lower()}"), kind
        )
        matrix = cls(
            [[s.QQ.zero, s.QQ.one]] if kind == "DDM" else {0: {1: s.QQ.one}},
            (1, 2),
            s.QQ,
        )
        assert matrix.getitem(0, 0) == s.QQ.zero
        matrix.setitem(0, 0, s.QQ(3, 2))
        assert matrix.getitem(0, 0) == s.QQ(3, 2)


def observe(value):
    if isinstance(value, (list, tuple)):
        return tuple(observe(item) for item in value)
    return str(value)


def qq_matrix(lib, kind):
    package = import_compat(lib)
    cls = getattr(importlib.import_module(f"{lib}.polys.matrices.{kind.lower()}"), kind)
    values = [[package.QQ(1), package.QQ(2)], [package.QQ(3), package.QQ(4)]]
    if kind == "SDM":
        values = {i: dict(enumerate(row)) for i, row in enumerate(values)}
    return cls(values, (2, 2), package.QQ)


@pytest.mark.parametrize(
    ("kind", "method"),
    [
        (kind, method)
        for kind in ("DDM", "SDM")
        for method in ("copy", "add", "det", "charpoly", "convert_to", "getitem")
        if kind == "DDM" or method != "getitem"
    ],
)
def test_shared_receiver_snapshot_matches_python_and_live_sympy(kind, method):
    outcomes = []
    for lib in ("sympy", "sympy_bela"):
        value = qq_matrix(lib, kind)
        args = {
            "add": (value,),
            "convert_to": (import_compat(lib).ZZ,),
            "getitem": (0, 1),
        }.get(method, ())
        outcomes.append(observe(getattr(value, method)(*args)))
    assert outcomes[0] == outcomes[1]


@pytest.mark.parametrize("kind", ["DDM", "SDM"])
def test_classmethod_uses_the_hosted_matrix_argument_runtime(kind):
    results = []
    for lib in ("sympy", "sympy_bela"):
        value = qq_matrix(lib, "DDM")
        cls = getattr(
            importlib.import_module(f"{lib}.polys.matrices.{kind.lower()}"), kind
        )
        results.append(observe(cls.from_ddm(value)))
        dm = importlib.import_module(f"{lib}.polys.matrices.domainmatrix").DomainMatrix
        results.append(str(dm.from_rep(value)))
    assert results[:2] == results[2:]


@pytest.mark.parametrize("kind", ["DDM", "SDM"])
@pytest.mark.parametrize("method", ["det", "convert_to"])
def test_hosted_kernel_error_retains_native_exception_class(kind, method):
    outcomes = []
    for lib in ("sympy", "sympy_bela"):
        package = import_compat(lib)
        value = qq_matrix(lib, kind)
        if method == "det":
            value.shape = (2, 3)
            args = ()
        else:
            value[0][0] = package.QQ(1, 2)
            args = (package.ZZ,)
        expected = (
            importlib.import_module(
                f"{lib}.polys.matrices.exceptions"
            ).DMNonSquareMatrixError
            if method == "det"
            else importlib.import_module(f"{lib}.polys.polyerrors").CoercionFailed
        )
        try:
            getattr(value, method)(*args)
        except expected as exc:
            outcomes.append((type(exc).__name__, str(exc)))
        else:
            pytest.fail("expected a matrix error")
    assert outcomes[0] == outcomes[1]


@pytest.mark.parametrize(
    ("rows", "shape"),
    [
        ([], (-1, 0)),
        ([[]], (1, -1)),
        ([[1, 2], [0, 3]], (2, -2)),
        ([], (10**30, 0)),
        ([[1]], (1, 10**30)),
    ],
)
def test_ddm_from_list_inconsistent_shape(rows, shape):
    for module in (sympy, sympy_bela):
        ddm = importlib.import_module(module.__name__ + ".polys.matrices.ddm").DDM
        error = importlib.import_module(
            module.__name__ + ".polys.matrices.exceptions"
        ).DMBadInputError
        with pytest.raises(error, match="Inconsistent row-list/shape"):
            ddm.from_list(rows, shape, module.ZZ)


@pytest.mark.parametrize("shape", [(0, -1), (0, 10**30), (0.0, -1), (False, 0)])
def test_ddm_empty_columns_are_metadata_not_allocation(shape):
    for module in (sympy, sympy_bela):
        ddm = importlib.import_module(module.__name__ + ".polys.matrices.ddm").DDM
        result = ddm.from_list([], shape, module.ZZ)
        assert list(result) == []
        assert result.shape == shape
        assert tuple(map(type, result.shape)) == tuple(map(type, shape))


def test_ddm_from_list_preserves_coefficients_and_copies_rows():
    for module in (sympy, sympy_bela):
        ddm = importlib.import_module(module.__name__ + ".polys.matrices.ddm").DDM
        marker = object()
        rows = [[marker, True, 2]]
        result = ddm.from_list(rows, (1.0, 3.0), module.QQ)
        assert result[0] is not rows[0]
        assert result[0][0] is marker
        assert result[0][1] is True
        assert type(result[0][2]) is int
        assert result.shape == (1.0, 3.0)
        rows[0][0] = None
        assert result[0][0] is marker


def test_ddm_from_list_retains_constructor_class():
    for module in (sympy, sympy_bela):
        ddm = importlib.import_module(module.__name__ + ".polys.matrices.ddm").DDM

        class SubDDM(ddm):
            pass

        assert type(SubDDM.from_list([[1]], (1, 1), module.ZZ)) is SubDDM


@pytest.mark.parametrize("rows", [((1,),), [(1,)], 42])
def test_ddm_rejects_bad_rows_before_unpacking_shape(rows):
    for module in (sympy, sympy_bela):
        ddm = importlib.import_module(module.__name__ + ".polys.matrices.ddm").DDM
        error = importlib.import_module(
            module.__name__ + ".polys.matrices.exceptions"
        ).DMBadInputError
        with pytest.raises(error, match="rowslist must be a list of lists"):
            ddm.from_list(rows, (1, 1), module.ZZ)


def classes(lib):
    s = import_compat(lib)
    dense = importlib.import_module(f"{lib}.polys.matrices.ddm").DDM
    sparse = importlib.import_module(f"{lib}.polys.matrices.sdm").SDM
    return s, dense, sparse


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("kind", ["dense", "sparse"])
def test_copy_deepcopy_and_pickle(lib, kind):
    s, dense, sparse = classes(lib)
    cls = dense if kind == "dense" else sparse
    data = [[1, 2]] if kind == "dense" else {0: {0: 1, 1: 2}}
    a = cls(data, (1, 2), s.ZZ)
    a.payload = []
    shallow = copy.copy(a)
    deep = copy.deepcopy(a)
    assert shallow is not a and shallow[0] is a[0]
    assert shallow.payload is a.payload
    assert deep is not a and deep[0] is not a[0]
    assert deep.payload is not a.payload
    for protocol in range(6):
        b = pickle.loads(pickle.dumps(a, protocol))
        assert type(b) is cls and b == a and vars(b) == vars(a)
    with pytest.raises(TypeError, match="unhashable type"):
        hash(a)


def shape_errors(lib, kind):
    s, dense, sparse = classes(lib)
    cls = dense if kind == "dense" else sparse
    out = []
    bad_input = importlib.import_module(
        f"{lib}.polys.matrices.exceptions"
    ).DMBadInputError
    data = [[1, 2]] if kind == "dense" else {0: {0: 1, 1: 2}}
    for shape in [(), (1,), (1, 2, 3), iter([1, 2]), (1, 1)]:
        obj = cls.__new__(cls)
        try:
            cls.__init__(obj, data, shape, s.ZZ)
        except (ValueError, TypeError, bad_input) as exc:
            out.append((type(exc).__name__, str(exc)))
        else:
            out.append("ok")
    return out


@pytest.mark.parametrize("kind", ["dense", "sparse"])
def test_invalid_shapes(kind):
    assert shape_errors("sympy_bela", kind) == shape_errors("sympy", kind)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_constructor_accepts_source_noncanonical_dimensions(lib):
    s, dense, sparse = classes(lib)
    d = dense([[1, 2]], (1.0, 2.0), s.ZZ)
    assert d.rows == 1.0 and type(d.rows) is float
    assert dense([], (0, -1), s.ZZ).cols == -1
    shape = [1, 2]
    a = sparse({0: {0: 0}}, shape, s.ZZ)
    assert a.shape is shape and a[0][0] == 0


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_sparse_new_and_negative_setitem(lib):
    s, _, sparse = classes(lib)

    class Derived(sparse):
        pass

    a = Derived.new({}, (2, 2), s.ZZ)
    assert type(a) is Derived
    a.setitem(-1, -1, 7)
    assert a == {1: {1: 7}}
    row = a[1]
    a.setitem(-1, -1, 0)
    assert a == {} and row == {}
    with pytest.raises(IndexError, match="index out of range"):
        a.setitem(2, 0, 1)


def test_ddm_iter_items():
    for library in (sympy, sympy_bela):
        module = importlib.import_module(f"{library.__name__}.polys.matrices.ddm")
        matrix = module.DDM([[0, 2]], (1, 2), library.ZZ)
        assert list(matrix.iter_items()) == [((0, 1), 2)]


def modules(lib):
    return (
        importlib.import_module(f"{lib}.polys.matrices.ddm"),
        importlib.import_module(f"{lib}.polys.matrices.sdm"),
        import_compat(lib),
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_dense_slice_uses_module_class_not_subclass(lib):
    dense, _, top = modules(lib)

    class Child(dense.DDM):
        pass

    matrix = Child([[1, 2], [3, 4]], (2, 2), top.ZZ)
    result = matrix.extract_slice(slice(None, None, -1), slice(1, None))
    assert type(result) is dense.DDM
    assert result == dense.DDM([[4], [2]], (2, 1), top.ZZ)
    assert result[0] is not matrix[1]


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_empty_dense_slice_retains_columns(lib):
    dense, _, top = modules(lib)
    matrix = dense.DDM([], (0, 100), top.ZZ)
    result = matrix.extract_slice(slice(None), slice(3, 90, 7))
    assert result.shape == (0, 13)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_sparse_slice_uses_range_equality_not_index_coercion(lib):
    _, sparse, top = modules(lib)
    matrix = sparse.SDM({1.0: {2.0: 7}}, (3, 4), top.ZZ)
    result = matrix.extract_slice(slice(None), slice(None))
    assert result == sparse.SDM({1: {2: 7}}, (3, 4), top.ZZ)
