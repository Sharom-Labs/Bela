"""Differential geometry against SymPy (``sympy.diffgeom`` and
``sympy.diffgeom.rn``), with the core pieces it is built on: ``rcall``,
``Lambda``, ``ImmutableDenseNDimArray``, ``taylor_term`` and ``Subs``
equality up to its dummy variables. Each case is evaluated in both and
compared by ``str``, ``latex`` and ``pretty`` (``srepr`` where the trees
match)."""

import importlib
import pickle
import warnings

import pytest
import sympy
import sympy.diffgeom
import sympy.diffgeom.rn
import sympy.tensor.array
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.diffgeom as _bela_sympy_diffgeom  # noqa: F401 - load the submodule
import sympy_bela.sympy.diffgeom.rn as _bela_sympy_diffgeom_rn  # noqa: F401 - load the submodule
import sympy_bela.sympy.tensor.array as _bela_sympy_tensor_array  # noqa: F401 - load the submodule
from compat_imports import import_compat
from hypothesis import given
from hypothesis import strategies as st
from module_namespace import public

# Compared by str, latex and pretty.
CASES = [
    "R2",
    "R2_origin",
    "R2_r",
    "R2_p.dim",
    "R2.x",
    "R2.e_theta",
    "R2.dr",
    "R2_r.symbols",
    "R2_r.transform(R2_p)",
    "R2_r.transform(R2_p, [1, 2])",
    "R2_p.jacobian(R2_r)",
    "R2_p.jacobian(R2_r, [1, pi/2])",
    "R2_r.jacobian_determinant(R2_p)",
    "R2_r.symbols[1].rewrite(R2_p)",
    "R2_p.point([r, 3*pi/4]).coords(R2_r)",
    "R2.x(R2_p.point([r, 0]))",
    "(R2.x**2 + R2.y**2).rcall(R2_p.point([r, 0]))",
    "R2.x*R2.e_y + R2.dx",
    "Differential(f(R2.x, R2.y))",
    "Differential(f(R2.x, R2.y))(R2.e_x)",
    "Differential(Differential(R2.x))",
    "Commutator(R2.e_x, R2.e_y)",
    "Commutator(R2.e_x, R2.e_r)",
    "Commutator(R2.x*R2.e_x, R2.x*R2.e_y)",
    "TensorProduct(R2.dx, R2.dy)(R2.e_x, R2.e_y)",
    "TensorProduct(R2.dx, R2.x*R2.dy)(R2.x*R2.e_x, R2.e_y)",
    "TensorProduct(R2.e_x, R2.e_y)(R2.x**2, R2.y**2)",
    "(TensorProduct(R2.dx, R2.dx) + 3*TensorProduct(R2.dy, R2.dy)).rcall(R2.e_y)",
    "WedgeProduct(R2.dx, R2.dy)(R2.e_y, R2.e_x)",
    "WedgeProduct(R2.e_x, R2.e_y)(R2.y, None)",
    "LieDerivative(R2.e_x, R2.x)",
    "LieDerivative(R2.e_x, R2.e_r)",
    "LieDerivative(R2.e_x, TensorProduct(R2.dx, R2.dy))",
    "covariant_order(R2.x*R2.dy + R2.dx)",
    "contravariant_order(R2.x*R2.e_y + R2.e_x)",
    "contravariant_order(R2.e_x*R2.e_y)",
    "twoform_to_matrix(R2.x*TensorProduct(R2.dx, R2.dx) + TensorProduct(R2.dy, R2.dy))",
    "metric_to_Christoffel_1st(R2.x*TensorProduct(R2.dx, R2.dx) + TensorProduct(R2.dy, R2.dy))",
    "metric_to_Christoffel_2nd(R2.x*TensorProduct(R2.dx, R2.dx) + TensorProduct(R2.dy, R2.dy))",
    "metric_to_Riemann_components(polar_metric)",
    "metric_to_Ricci_components(polar_metric)",
    "vectors_in_basis(R2_p.e_r, R2_r)",
    "intcurve_series(R2_r.e_x, t, R2_r.point([x, y]), n=3)",
    "intcurve_series(R2_r.e_x, t, R2_r.point([x, y]), n=3, coord_sys=R2_p, coeffs=True)[1]",
    "intcurve_diffequ(-R2.y*R2.e_x + R2.x*R2.e_y, t, R2_r.point([0, 1]), R2_p)",
    "BaseCovarDerivativeOp(R2_r, 0, metric_to_Christoffel_2nd(flat))(R2.x*R2.e_x)",
    "CovarDerivativeOp(R2.x*R2.e_x, metric_to_Christoffel_2nd(flat))(R2.x*R2.e_x)",
    "R3_s.transform(R3_c)",
    "R3_r.jacobian(R3_s)",
    "C2.transform(C1)",
    "C1.transform(C3)",
    "C3.transform(C1)",
    "R2_b.transform(R2_a)",
    "R2_d.transform(R2_c)",
    # -- the core pieces
    "Lambda((x, y), x + y)(1, 2)",
    "Lambda(x, x**2)",
    "Lambda((x, y), x + y).free_symbols",
    "Lambda((x, (y, t)), x*y*t)(1, (2, 3))",
    "Lambda(x, x**2)(1, 2)",
    "ImmutableDenseNDimArray([[1, 2], [3, x]])",
    "ImmutableDenseNDimArray([1, 2, 3, 4], (2, 2))[1, 0]",
    "ImmutableDenseNDimArray([1, 2, 3, 4], (2, 2))[1]",
    "ImmutableDenseNDimArray([1, 2, 3, 4, 5, 6, 7, 8], (2, 2, 2))[0, :, :]",
    "ImmutableDenseNDimArray([1, 2, 3, 4], (2, 2)).shape",
    "ImmutableDenseNDimArray([1, 2, 3, 4], (2, 2)).rank()",
    "ImmutableDenseNDimArray([1, 2, 3, 4], (2, 2)).tolist()",
    "len(ImmutableDenseNDimArray([1, 2, 3, 4], (2, 2)))",
    "list(ImmutableDenseNDimArray([1, 2, 3, 4], (2, 2)))",
    "ImmutableDenseNDimArray([x, 2], (2,)).applyfunc(lambda e: e + 1)",
    "ImmutableDenseNDimArray([[1, 2], [3, x]]) == ImmutableDenseNDimArray([1, 2, 3, x], (2, 2))",
    "[cos(t).taylor_term(i, t) for i in range(6)]",
    "[sin.taylor_term(i, t) for i in range(6)]",
    "exp(x).taylor_term(3, t, t**2/2)",
    "(x*f(R2.x) + 1).rcall(R2_r.point([2, 3]))",
    "Subs(Derivative(f(Dummy('xi')), Dummy('xi')), Dummy('xi'), x)",
    "Subs(f(z), z, x) == Subs(f(z), z, x)",
    "vectors_in_basis(z**2 + 1, None)",
    "R2.e_x(3)",
]


def namespace(M):
    dg = M.diffgeom
    rn = dg.rn
    ns = public(M)
    ns.update({k: getattr(dg, k) for k in dg.__all__})
    ns.update({k: getattr(rn, k) for k in rn.__all__})
    ns["ImmutableDenseNDimArray"] = M.tensor.array.ImmutableDenseNDimArray
    x, y, z, t = M.symbols("x y z t")
    ns.update(x=x, y=y, z=z, t=t, r=M.Symbol("r"), f=M.Function("f"))
    R2, TP = rn.R2, dg.TensorProduct
    ns["flat"] = TP(R2.dx, R2.dx) + TP(R2.dy, R2.dy)
    ns["polar_metric"] = M.exp(2 * R2.r) * TP(R2.dr, R2.dr) + R2.r**2 * TP(
        R2.dtheta, R2.dtheta
    )
    a, b, c, d, e, g = M.symbols("a b c d e g")
    rel = {
        ("C1", "C2"): [(a, b), (2 * a, 3 * b + 1)],
        ("C3", "C2"): [(e, g), (-e - 2, 2 * g)],
    }
    ns.update(
        {
            n: dg.CoordSystem(n, rn.R2_origin, s, rel)
            for n, s in (("C1", (a, b)), ("C2", (c, d)), ("C3", (e, g)))
        }
    )
    p, q = M.symbols("p q", positive=True)
    rel = {("first", "second"): [(p,), (-p,)]}
    ns["R2_a"] = dg.CoordSystem("first", rn.R2_origin, [p], rel)
    ns["R2_b"] = dg.CoordSystem("second", rn.R2_origin, [q], rel)
    rel = {("first", "second"): [(c,), (c**2,)]}
    ns["R2_c"] = dg.CoordSystem("first", rn.R2_origin, [c], rel)
    ns["R2_d"] = dg.CoordSystem("second", rn.R2_origin, [d], rel)
    return ns


def show(M, v):
    if isinstance(v, (tuple, list)):
        return repr(type(v).__name__) + repr([show(M, a) for a in v])
    if isinstance(v, (set, frozenset)):
        return repr(sorted(str(a) for a in v))
    if isinstance(v, (bool, type(None), str, int)):
        return repr(v)
    return " | ".join([str(v), M.latex(v), M.pretty(v), M.pretty(v, use_unicode=False)])


def run(M, src):
    try:
        return show(M, eval(src, namespace(M)))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


# Compared by srepr: the trees are SymPy's. (Not yet for the coordinate
# systems and their fields: SymPy recreates the coordinate symbols with an
# explicit commutative=True, which bela's symbols don't keep.)
SREPR_CASES = [
    "R2",
    "R2_origin",
    "Lambda((x, y), x + y)",
    "ImmutableDenseNDimArray([[1, 2], [3, x]])",
    "metric_to_Christoffel_1st(TensorProduct(R2.dx, R2.dx) + TensorProduct(R2.dy, R2.dy))",
]


@pytest.mark.parametrize("src", SREPR_CASES)
def test_srepr_as_sympy(src):
    assert sympy_bela.srepr(eval(src, namespace(sympy_bela))) == sympy.srepr(
        eval(src, namespace(sympy))
    )


def test_coordinate_symbols_belong_to_their_system():
    rn = sympy_bela.diffgeom.rn
    x2, x3 = rn.R2_r.symbols[0], rn.R3_r.symbols[0]
    assert str(x2) == str(x3) == "x"
    assert x2 != x3
    assert x2 != sympy_bela.Symbol("x", real=True)
    assert x2 == rn.R2_r.symbols[0]
    assert x2.coord_sys == rn.R2_r and x3.coord_sys == rn.R3_r
    assert x2.index == 0 and x2.is_real
    assert type((x2 + 1).args[1]) is sympy_bela.diffgeom.CoordinateSymbol
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # pickling copies the deprecated lists
        assert pickle.loads(pickle.dumps(x2)) == x2


@given(st.integers(min_value=1, max_value=4))
def test_explicit_chart_symbols_retain_generator_assumptions(dimension):
    dg = sympy_bela.diffgeom
    patch = dg.Patch("P", dg.Manifold("M", dimension))
    coords = [sympy_bela.Symbol(f"q{i}", positive=True) for i in range(dimension)]
    chart = dg.CoordSystem("C", patch, coords)
    for i, coordinate in enumerate(chart.args[2]):
        assert (
            sympy_bela.srepr(coordinate)
            == f"Symbol('q{i}', positive=True, commutative=True)"
        )
    # Omitted coordinates are constructed directly rather than reconstructed
    # from the supplied symbols' assumption generators.
    default = dg.CoordSystem("D", patch)
    assert sympy_bela.srepr(default.args[2][0]) == "Symbol('D_0', real=True)"


def test_subs_equal_up_to_dummies():
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f")
    a, b = sympy_bela.Dummy("xi"), sympy_bela.Dummy("xi")
    s1 = sympy_bela.Subs(sympy_bela.Derivative(f(a), a), a, x)
    s2 = sympy_bela.Subs(sympy_bela.Derivative(f(b), b), b, x)
    assert s1 == s2
    assert s1 - s2 == 0


def test_deprecated_api_warns():
    from sympy_bela.sympy.utilities.exceptions import SymPyDeprecationWarning

    dg = sympy_bela.diffgeom
    m = dg.Manifold("M", 2)
    p = dg.Patch("P", m)
    with pytest.warns(SymPyDeprecationWarning):
        dg.CoordSystem("Car2d", p, names=["x", "y"])
    with pytest.warns(SymPyDeprecationWarning):
        list(m.patches)
    rn = dg.rn
    m2 = sympy_bela.Matrix(
        [sympy_bela.Symbol("a", positive=True), sympy_bela.Symbol("b", positive=True)]
    )
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        back = rn.R2_p.coord_tuple_transform_to(
            rn.R2_r, rn.R2_r.coord_tuple_transform_to(rn.R2_p, m2)
        )
    assert back.applyfunc(sympy_bela.simplify) == m2


def _deprecated_attrs(m):
    """The deprecated mutable attributes of ``m.diffgeom``'s objects: each
    construction makes a new object with its own ``patches``,
    ``coord_systems`` and ``transforms``, which the constructors of the
    objects they are given append to, as in SymPy."""
    import gc

    dg = m.diffgeom
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        m1 = dg.Manifold("M", 2)
        p1 = dg.Patch("P", m1)
        m2 = dg.Manifold("M", 2)
        p2 = dg.Patch("P", m1)
        c1 = dg.CoordSystem("C", p1, [m.Symbol("x"), m.Symbol("y")])
        c2 = dg.CoordSystem("C", p1, [m.Symbol("x"), m.Symbol("y")])
        out = [
            str(list(m1.patches)),
            str(list(m2.patches)),
            m2 is m1,
            m2 == m1,
            p1.manifold is m1,
            p2.manifold is m1,
            p1 is p2,
            str(list(p1.coord_systems)),
            str(list(p2.coord_systems)),
            c1.patch is p1,
            c1 is c2,
            str(dict(c1.transforms)),
            c1.point([[1, 2]]).args[0] is c1,
            type(c1.point([[1, 2]]).args[1]).__name__,
            c1.point([[1, 2]]).args[1].shape,
            c1.point([[1, 2]]).coords().shape,
            m1.patches.message,
            p1.coord_systems.message,
            c1.transforms.message,
            type(m1.patches).__name__,
            type(c1.transforms).__mro__[1].__name__,
            sorted(vars(m1)),
            sorted(vars(c1)),
        ]
        del m1, m2, p1, p2, c1, c2
        gc.collect()
        out.append(str(list(dg.Manifold("M", 2).patches)))
    return out


def test_deprecated_attrs_as_sympy():
    assert _deprecated_attrs(sympy_bela) == _deprecated_attrs(sympy)


def test_deprecated_attrs_after_collected_cycle():
    """Objects of an earlier test (``Patch('P', Manifold('M', 2))``, whose
    manifold lists the patch: a cycle) collected before a new
    ``Manifold('M', 2)``: its ``patches`` is new and warns on reading."""
    import gc

    from sympy_bela.sympy.utilities.exceptions import SymPyDeprecationWarning

    dg = sympy_bela.diffgeom

    def earlier():
        a, b = sympy_bela.symbols("a b", real=True)
        p = dg.Patch("P", dg.Manifold("M", 2))
        dg.CoordSystem("C", p, [a, b])
        return sympy_bela.Tuple(p)  # keeps the nodes, not the objects

    held = earlier()  # noqa: F841 - the nodes stay alive
    gc.collect()
    m = dg.Manifold("M", 2)
    with pytest.warns(SymPyDeprecationWarning):
        assert list(m.patches) == []
    dg.Patch("P", m)
    with pytest.warns(SymPyDeprecationWarning):
        assert len(list(m.patches)) == 1


def _coordinate_oracle():
    """Covariant derivative components from the coordinate formula, without
    calling diffgeom."""
    x, y = sympy.symbols("x y", real=True)
    answers = []
    for polar in (False, True):
        for a, b in ((1, 0), (0, 1), (x, y)):
            for p, q in ((x, 0), (0, y), (x, y)):
                cx = a * sympy.diff(p, x) + b * sympy.diff(p, y)
                cy = a * sympy.diff(q, x) + b * sympy.diff(q, y)
                if polar:
                    cx -= x * b * q
                    cy += (a * q + b * p) / x
                answers.append((str(sympy.simplify(cx)), str(sympy.simplify(cy))))
    return answers


def _covariant_components():
    dg = sympy_bela.diffgeom.diffgeom
    x, y = sympy_bela.symbols("x y", real=True)
    cs = dg.CoordSystem("collision", dg.Patch("p", dg.Manifold("m", 2)), (x, y))
    fx, fy = cs.base_scalars()
    ex, ey = cs.base_vectors()
    fields = (fx * ex, fy * ey, fx * ex + fy * ey)
    answers = []
    for polar in (False, True):
        connection = (
            [[[0, 0], [0, -fx]], [[0, 1 / fx], [1 / fx, 0]]]
            if polar
            else [[[0, 0], [0, 0]], [[0, 0], [0, 0]]]
        )
        for wrt in (ex, ey, fx * ex + fy * ey):
            op = dg.CovarDerivativeOp(wrt, connection)
            for field in fields:
                result = op(field).expand()
                a, b = result.coeff(ex), result.coeff(ey)
                assert sympy_bela.simplify(result - a * ex - b * ey) == 0
                answers.append(
                    tuple(
                        str(sympy_bela.simplify(v.subs([(fx, x), (fy, y)]))) for v in (a, b)
                    )
                )
    return answers


def test_covariant_derivative_matches_coordinate_formula():
    assert _covariant_components() == _coordinate_oracle()


def _uncached(lib):
    r = import_compat(lib)
    dg = importlib.import_module(f"{lib}.diffgeom.diffgeom")
    cs = dg.CoordSystem(
        "uncached", dg.Patch("p", dg.Manifold("m", 2)), r.symbols("a b")
    )
    _, y = cs.base_scalars()
    _, ey = cs.base_vectors()
    field = y * ey
    assert field.atoms(dg.BaseVectorField) == {ey}
    assert field.atoms(dg.BaseScalarField) == {y}
    assert field.has(dg.BaseVectorField)
    converted = dg.vectors_in_basis(field, cs)
    assert converted.atoms(dg.BaseVectorField) == {ey}
    return str(
        dg.BaseCovarDerivativeOp(cs, 0, [[[0, 0], [0, 0]], [[0, 0], [0, 0]]])(field)
    )


def test_fresh_fields_query_types_and_covariant_substitution():
    assert _uncached("sympy_bela") == _uncached("sympy") == "0"


def _tensor_orders(lib):
    root = import_compat(lib)
    dg = importlib.import_module(f"{lib}.diffgeom.diffgeom")
    p = dg.Patch("P_orders", dg.Manifold("M_orders", 2))
    chart = dg.CoordSystem("C_orders", p, root.symbols("x y"))
    x, _y = chart.base_scalars()
    vx, vy = chart.base_vectors()
    dx, dy = chart.base_oneforms()
    expressions = [
        None,
        2,
        [],
        root.Symbol("z"),
        x,
        vx,
        dx,
        vx + vy,
        dx + dy,
        x + vx,
        x + dx,
        vx * vy,
        dx * dy,
        x * dx,
        dx**2,
        vx**2,
        dg.TensorProduct(dx, dy),
        dg.TensorProduct(vx, vy),
        dg.TensorProduct(vx, dx),
        dg.WedgeProduct(dx, dy),
        dg.TensorProduct(dg.TensorProduct(dx, dy), dx),
    ]
    results = []
    for fn in (dg.covariant_order, dg.contravariant_order):
        for expression in expressions:
            for strict in (False, True):
                try:
                    result = fn(expression, strict)
                    results.append((type(result).__name__, str(result)))
                except Exception as exc:  # noqa: BLE001 - the error is the result
                    results.append((type(exc).__name__, str(exc)))
    return results, (
        dg.TensorProduct(dx) is dx,
        dg.TensorProduct() == root.S.One,
        str(dg.TensorProduct(2, x, dx, dy)),
        str(dg.WedgeProduct(dx, dy)),
        type(dg.WedgeProduct(dx, dy)).__name__,
    )


def test_tensor_orders_as_sympy():
    assert _tensor_orders("sympy_bela") == _tensor_orders("sympy")


def _tensor_functions_product(lib):
    root = import_compat(lib)
    dg = importlib.import_module(f"{lib}.diffgeom.diffgeom")
    arrays = importlib.import_module(f"{lib}.tensor.functions")
    # Load diffgeom's TensorProduct before calling the array one.
    assert dg.TensorProduct is not arrays.TensorProduct
    product = arrays.TensorProduct(root.MatrixSymbol("A", 2, 3))
    return type(product).__name__, str(product), product.rank()


def test_tensor_functions_tensorproduct_unaffected_by_diffgeom():
    assert _tensor_functions_product("sympy_bela") == _tensor_functions_product("sympy")


def _legacy_transforms(lib):
    root = import_compat(lib)
    dg = importlib.import_module(f"{lib}.diffgeom.diffgeom")
    x, y = root.symbols("x y")
    p = dg.Patch("P", dg.Manifold("M", 2))
    a = dg.CoordSystem("A", p, (x, y))
    b = dg.CoordSystem("B", p, (x, y))
    fresh = dg.CoordSystem("A", p, (x, y))
    retained = a.transforms
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        a.connect_to(b, (x, y), (2 * x + y, x - y))
        forward = a.coord_tuple_transform_to(b, (5, 3))
        backward = b.coord_tuple_transform_to(fresh, (13, 2))
        identity = a.coord_tuple_transform_to(fresh, [[5, 3]])
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        return {
            "alias": a.transforms is retained,
            "independent": not fresh.transforms,
            "forward": str(forward),
            "backward": str(backward),
            "identity": (str(identity), identity.shape),
            "types": tuple(type(m).__name__ for m in (forward, backward, identity)),
            "warnings": [type(w.message).__name__ for w in caught],
            "map_shapes": tuple(m.shape for m in retained[b]),
            "immutable": all(
                type(m).__name__ == "ImmutableDenseMatrix" for m in retained[b]
            ),
        }


def test_deprecated_connect_to_and_transforms_as_sympy():
    assert _legacy_transforms("sympy_bela") == _legacy_transforms("sympy")


def _dummyfy_one_shot(lib):
    root = import_compat(lib)
    dg = importlib.import_module(f"{lib}.diffgeom.diffgeom")
    x = root.Symbol("x")
    dummies, expressions = dg.dummyfy(iter([x]), [x + 1])
    return (
        str(dummies),
        str(expressions),
        tuple(dummies.shape),
        tuple(expressions.shape),
    )


def test_dummyfy_argument_iterator_is_not_replayed():
    assert _dummyfy_one_shot("sympy_bela") == _dummyfy_one_shot("sympy")


def _coordinate_symbols(lib):
    root = import_compat(lib)
    dg = importlib.import_module(f"{lib}.diffgeom.diffgeom")
    patch = dg.Patch("P", dg.Manifold("M", 2))
    x, y = root.symbols("x y", positive=True)
    first = dg.CoordSystem("C", patch, [x, y])
    second = dg.CoordSystem("C", patch, [x, y])
    symbols = first.symbols
    negative = dg.CoordinateSymbol(first, -1, positive=True)
    return (
        [item.coord_sys is first for item in symbols],
        [item.index for item in symbols],
        [item.is_positive for item in symbols],
        negative.coord_sys is first,
        negative.index,
        str(negative),
        second is not first,
    )


def test_coordinate_symbol_parent_assumptions_and_negative_index():
    assert _coordinate_symbols("sympy_bela") == _coordinate_symbols("sympy")


def _chart_symbols(lib):
    root = import_compat(lib)
    dg = importlib.import_module(f"{lib}.diffgeom.diffgeom")
    patch = dg.Patch("cache_patch", dg.Manifold("cache_manifold", 1))
    coordinate = root.Symbol("cache_coordinate", real=True)
    a = dg.CoordSystem("cache_A", patch, [coordinate])
    b = dg.CoordSystem("cache_B", patch, [coordinate])
    first = dg.CoordinateSymbol(a, 0, real=True)
    original_parent = first.coord_sys
    second = dg.CoordinateSymbol(b, 0, real=True)
    repeated = dg.CoordinateSymbol(b, 0, real=True)
    return (
        first is second,
        original_parent is a,
        first.coord_sys is a,
        second.coord_sys is b,
        first == second,
        repeated is second,
    )


def test_coordinate_symbol_cache_keeps_chart():
    # SymPy's cache retargets the first symbol to the second chart (verified
    # bug 31); bela keeps (chart, index) symbols apart.
    assert _chart_symbols("sympy") == (True, True, False, True, True, True)
    assert _chart_symbols("sympy_bela") == (False, True, True, True, False, True)
