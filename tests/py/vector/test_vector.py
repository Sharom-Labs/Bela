"""``sympy.vector`` against SymPy: coordinate systems, vectors, dyadics,
products, ``express``, the differential operators and the field
functions. Each case is evaluated in both and compared by ``str``,
``srepr``, ``latex`` and ``pretty``."""

import pytest
import sympy
import sympy.vector
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.vector as _bela_sympy_vector  # noqa: F401 - load the submodule
from module_namespace import public

SETUP = """
a, b, c, q, t = symbols('a b c q t')
C = CoordSys3D('C')
N = CoordSys3D('N')
A = N.orient_new_axis('A', q, N.k)
B = A.orient_new_axis('B', b, A.i)
D = N.locate_new('D', a*N.i + b*N.j)
S = CoordSys3D('S', transformation='spherical')
Y = CoordSys3D('Y', 'cylindrical')
i, j, k = C.base_vectors()
x, y, z = C.base_scalars()
delop = Del()
f = Function('f')
"""

CASES = [
    "C.i",
    "C.x",
    "Vector.zero",
    "Dyadic.zero",
    "-C.i",
    "2*a*C.i",
    "C.i*C.x*C.y",
    "a*C.i + b*C.j + 2*C.k",
    "C.i + C.j",
    "C.x*C.i + C.z**2*C.j",
    "(a + b)*C.j - C.k",
    "(a**2 + N.x)*N.i + N.k",
    "(a**2 + b)*N.i + 3*(A.y - c)*N.k",
    "N.i + A.k",
    "3*N.x**2*A.y",
    "C.i/2",
    "(C.i + C.j)/a",
    "Add(C.i, C.j)",
    "Mul(2, C.i)",
    "VectorAdd(a*C.i, b*C.i, C.j)",
    "VectorMul(a, b*C.i + C.k)",
    "(C.i + C.j).components",
    "C.i | C.j",
    "a*(C.i | C.j) - (C.j | C.k)",
    "(a*C.i + C.j) | (b*C.j - C.k)",
    "(C.i | C.i) & C.i",
    "C.j & (C.j | C.k)",
    "(C.i | C.j) ^ C.k",
    "C.k ^ (C.i | C.j)",
    "(C.i | C.j).to_matrix(C)",
    "Cross(C.i, C.j)",
    "Cross(C.j, C.i)",
    "Cross(C.x*C.i, C.y*C.j).doit()",
    "Dot(C.x*C.i, C.i + C.j)",
    "Dot(C.x*C.i, C.i + C.j).doit()",
    "cross(C.x*C.i + C.z**2*C.j, C.x*C.i + C.y*C.j + C.z*C.k)",
    "dot(C.x*C.i + C.z**2*C.j, C.x*C.i + C.y*C.j + C.z*C.k)",
    "N.i.dot(A.j)",
    "N.i.cross(A.k)",
    "(A.i + A.j).cross(N.i)",
    "express(A.i, N)",
    "express(N.i, B)",
    "express(A.x*A.i + A.y*A.j, N, variables=True)",
    "express(N.i | N.j, A)",
    "express(A.x*N.y, A, variables=True)",
    "A.rotation_matrix(N)",
    "B.rotation_matrix(N)",
    "A.scalar_map(N)",
    "D.scalar_map(N)",
    "D.position_wrt(N)",
    "D.origin.express_coordinates(N)",
    "N.orient_new_body('E', q, b, c, '123').rotation_matrix(N)",
    "N.orient_new_space('E', q, b, c, '312').rotation_matrix(N)",
    "N.orient_new_quaternion('E', a, b, c, q).rotation_matrix(N)",
    "AxisOrienter(q, N.k).rotation_matrix(N)",
    "S.lame_coefficients()",
    "Y.lame_coefficients()",
    "S.transformation_to_parent()",
    "(C.i + C.j).magnitude()",
    "(a*C.i).normalize()",
    "(C.i + C.j + C.k).projection(3*C.i + 4*C.j)",
    "(C.i + C.j).to_matrix(A)",
    "(C.i + A.j).separate()",
    "matrix_to_vector(Matrix([a, b, c]), C)",
    "gradient(x*y*z)",
    "gradient(x*y*z, doit=False)",
    "divergence(x*y*z*(i + j + k))",
    "divergence(x*i, doit=False)",
    "curl(x*y*z*(i + j + k))",
    "curl(2*x**2*j, doit=False)",
    "delop(x)",
    "delop & (x*i)",
    "delop ^ (x*j)",
    "(i & delop)(x*y*z)",
    "laplacian(x**2*y**2*z**2)",
    "laplacian(x*y**2*z*(i + j + k))",
    "laplacian(S.r + S.theta + S.phi)",
    "gradient(3*S.r*S.phi + 4*S.theta)",
    "divergence(Y.r*Y.i + Y.theta*Y.j + Y.z*Y.k)",
    "curl(S.r*S.j + S.phi*S.k)",
    "Gradient(x*y)",
    "Divergence(x*i)",
    "Curl(x*j)",
    "Laplacian(x**2 + y**2)",
    "Laplacian(x**2 + y**2).doit()",
    "directional_derivative(x*y*z, 3*i + 4*j + k)",
    "is_conservative(y*z*i + x*z*j + x*y*k)",
    "is_conservative(x*j)",
    "is_solenoidal(y*z*i + x*z*j + x*y*k)",
    "scalar_potential(y*z*i + x*z*j + x*y*k, C)",
    "scalar_potential(z*A.i + A.x*k, C)",
    "scalar_potential_difference(y*z*i + x*z*j + x*y*k, C, C.origin, C.origin.locate_new('P', i + 2*j))",
    "gradient(N.x*C.y)",
    "divergence(3*N.i*N.x*N.z + C.j*C.x*A.z)",
    "(sin(a) + cos(a))**2*i - j",
    "trigsimp((sin(a) + cos(a))**2*i - j)",
    "simplify((1/a + 1/b)*i)",
    "((1/a + 1/b)*i).factor()",
    "(f(a)*i + a**2*j - k).diff(a)",
    "Derivative(f(a)*i + a**2*j, a)",
    "Derivative(f(a)*i + a**2*j, a).doit()",
    "(I*i + (1 + I)*j + 2*k).conjugate()",
    "(3*i + a*k).subs(a, 1)",
    "(3*i + a*k).evalf(subs={a: 1})",
    "(a*C.i + C.x*C.j).free_symbols",
    "(a*C.i).atoms(BaseScalar, BaseVector)",
    "C.i.kind",
    "C.x.kind",
    "Mul(2, C.i).kind",
    "(C.i + C.j).kind",
    "(C.i | C.j).kind",
    "Point('P').locate_new('Q', a*C.i).position_wrt(Point('P'))",
    "ParametricRegion((t, t**2), (t, 0, 1))",
    "ParametricRegion((t, t**2), (t, 0, 1)).limits",
    "ImplicitRegion((a, b), a**2 + b**2 - 4)",
    "ImplicitRegion((a, b), Eq(a*b, 1)).degree",
    "C.x.diff(C.x)",
    "(C.x*C.y**2).diff(C.y)",
    "VectorZero().normalize()",
    "C.i - C.i",
    "(C.i | C.j) * 0",
    "2*C.x*C.i + C.x*C.i",
    # Zero vectors and dyadics keep their types through doit/evalf/diff.
    "Vector.zero.diff()",
    "Vector.zero.doit(deep=False)",
    "Dyadic.zero.doit(deep=False)",
    'Vector.zero.evalf("bad", maxn="bad")',
    "(Rational(1, 3)*C.i).evalf(20)",
    "(Rational(1, 3)*(C.i | C.j)).evalf(20)",
    # Coefficient splitting keeps the int zero; maps keep the family.
    "(2*C.i + 3*C.j).as_coeff_add(a)",
    "(4*(C.i | C.j)).as_coeff_add(a)",
    "Vector.zero.as_coeff_add(a)",
    "((sin(a)**2 + cos(a)**2)*C.i).simplify()",
    "((sin(a)**2 + cos(a)**2)*C.i).trigsimp()",
    "((sin(a)**2 + cos(a)**2)*C.i).factor()",
    "((sin(a)**2 + cos(a)**2)*(C.i | C.j)).simplify()",
    "((sin(a)**2 + cos(a)**2)*(C.i | C.j)).trigsimp()",
    "((sin(a)**2 + cos(a)**2)*(C.i | C.j)).factor()",
]

# Cases where SymPy's result depends on its history, compared only in the
# forms (str, srepr, latex, pretty) that don't:
#  - SymPy's BaseDyadic has no commutativity until a DyadicAdd of one term
#    sets it on the instance, so the order of a DyadicMul's factors varies;
#  - SymPy's subs rebuilds base scalars without their LaTeX and pretty
#    names (``x_0``); bela's keep them.
SOME_FORMS = {
    "a*(C.i | C.j) - (C.j | C.k)": (0, 2, 3),
    "(a*C.i + C.j) | (b*C.j - C.k)": (0, 2, 3),
    "express(A.x*A.i + A.y*A.j, N, variables=True)": (0, 1),
}

ERRORS = [
    "BaseVector(3, C)",
    "BaseVector(0, Vector.zero)",
    "C.i.dot(1)",
    "C.i.outer(1)",
    "C.i * C.j",
    "C.i / C.j",
    "C.i / 0",
    "Vector.zero + 1",
    "BaseDyadic(C.i + C.j, C.k)",
    "CoordSys3D('E', transformation={a: a})",
    "CoordSys3D('E', vector_names=['a', 'b'])",
    "BodyOrienter(a, b, c, '1234')",
    "scalar_potential(x*j, C)",
    "Vector.zero.diff(C.i)",
]


def namespace(M):
    ns = public(M, "__")
    ns.update({k: getattr(M.vector, k) for k in M.vector.__all__})
    exec(SETUP, ns)  # noqa: S102
    return ns


@pytest.fixture(scope="module")
def spaces():
    return namespace(sympy_bela), namespace(sympy)


def forms(M, ns, src):
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(r, (dict, set, frozenset, bool, type(None))) or type(
        r
    ).__name__.endswith("Kind"):
        return repr(sorted(map(str, r)) if isinstance(r, (dict, set)) else r)
    out = [str(r), M.srepr(r)]
    try:
        out.append(M.latex(r))
    except Exception as e:  # noqa: BLE001
        out.append(f"ERR {type(e).__name__}")
    try:
        out.append(M.pretty(r, use_unicode=True, wrap_line=False))
    except Exception as e:  # noqa: BLE001
        out.append(f"ERR {type(e).__name__}")
    return out


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(spaces, src):
    rs, py = spaces
    ours, theirs = forms(sympy_bela, rs, src), forms(sympy, py, src)
    if src in SOME_FORMS:
        ours = [ours[n] for n in SOME_FORMS[src]]
        theirs = [theirs[n] for n in SOME_FORMS[src]]
    assert ours == theirs


@pytest.mark.parametrize("src", ERRORS)
def test_same_error(spaces, src):
    rs, py = spaces
    assert forms(sympy_bela, rs, src) == forms(sympy, py, src)


def test_custom_names():
    for M in (sympy_bela, sympy):
        E = M.vector.CoordSys3D(
            "E", vector_names=["x", "y", "z"], variable_names=["i", "j", "k"]
        )
        assert (str(E.i), str(E.x), E.i._pretty_form, E.x._latex_form) == (
            "E.i",
            "E.x",
            "i_E",
            r"\mathbf{\hat{x}_{E}}",
        )


def test_equality_and_hash():
    V = sympy_bela.vector
    C = V.CoordSys3D("C")
    i, j, k = C.base_vectors()
    v2 = 3 * i + 4 * j + 5 * k
    v3 = 2 * i + 4 * j + i + 4 * k + k
    assert v2 == v3 and hash(v2) == hash(v3)
    assert v2.func(*v2.args) == v2
    assert C == V.CoordSys3D("C")
    assert C.origin.func(*C.origin.args) == C.origin
    assert isinstance(
        sympy_bela.Matrix([i, j, k]).T * sympy_bela.Matrix([1, 2, 3]), sympy_bela.MatrixBase
    )
    assert isinstance(
        (sympy_bela.Matrix([i, j, k]).T * sympy_bela.Matrix([1, 2, 3]))[0], V.VectorAdd
    )
