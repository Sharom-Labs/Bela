"""Low-level Vector operations; constructor accepts arbitrary frame tokens.

The fixture supplies the frame protocol, without pretending ReferenceFrame is
ported. Matrix arithmetic and the Vector algorithms are checked against SymPy.
"""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


class FrameToken:
    def __init__(self, M, Vector, name, index):
        self.M = M
        self.name = name
        self.index = index
        self.str_vecs = [name + "." + axis for axis in "xyz"]
        self.latex_vecs = [name + axis for axis in "xyz"]
        self.basis = [
            Vector([(M.ImmutableMatrix([int(i == j) for i in range(3)]), self)])
            for j in range(3)
        ]
        self.x, self.y, self.z = self.basis

    def __iter__(self):
        return iter(self.basis)

    def dcm(self, other):
        if self is other:
            return self.M.eye(3)
        return (
            self.M.Matrix([[0, -1, 0], [1, 0, 0], [0, 0, 1]])
            if self.index < other.index
            else self.M.Matrix([[0, 1, 0], [-1, 0, 0], [0, 0, 1]])
        )


CASES = [
    "Vector(0)",
    "Vector([])",
    "Vector({})",
    "Vector([(M.zeros(3,1),N)])",
    "Vector([(M.ImmutableMatrix([1,2,3]),N),(M.ImmutableMatrix([-1,-2,-3]),N)])",
    "Vector([(M.ImmutableMatrix([1,2,3]),N),(M.ImmutableMatrix([-1,-2,-3]),N),(M.ImmutableMatrix([4,5,6]),A)])",
    "Vector(Vector(0))",
    "Vector({N: M.ImmutableMatrix([2,0,0])})",
    "v+w",
    "v-w",
    "-v",
    "0-v",
    "2*v",
    "M.S(2)*v",
    "x*v",
    "v/3",
    "v+0",
    "v==0",
    "Vector(0)==0",
    "v==v",
    "v==w",
    "v==x",
    "v.dot(w)",
    "v.dot(v)",
    "v.cross(w)",
    "v.magnitude()",
    "v.normalize()",
    "v.angle_between(w)",
    "v.to_matrix(N)",
    "v.applyfunc(lambda e:e**2)",
    "v.applyfunc(1)",
    "v.subs(x,2)",
    "v.xreplace({x:M.pi})",
    "v.simplify()",
    "v.doit()",
    "v.func(v.args)",
    "v.separate()",
    "str(v)",
    "M.latex(v)",
    "str(v+w)",
    "hash(Vector(0))",
    "v+1",
    "Vector(None)",
    "v.dot(2)",
]


def run(M, code):
    Vector = importlib.import_module(M.__name__ + ".physics.vector").Vector
    N = FrameToken(M, Vector, "N", 1)
    A = FrameToken(M, Vector, "A", 2)
    x = M.Symbol("x")
    v = Vector([(M.ImmutableMatrix([x, 2, -3]), N)])
    w = Vector([(M.ImmutableMatrix([1, -1, x]), A)])

    def norm(value):
        if isinstance(value, Vector):
            return [(str(mat), frame.name) for mat, frame in value.args]
        if isinstance(value, dict):
            return sorted((key.name, norm(v)) for key, v in value.items())
        if isinstance(value, (bool, str, int)):
            return value
        return str(value)

    try:
        value = eval(
            code, {"M": M, "Vector": Vector, "N": N, "A": A, "x": x, "v": v, "w": w}
        )
    except (TypeError, ValueError) as error:
        return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    return norm(value)


@pytest.mark.parametrize("code", CASES)
def test_vector_components(code):
    assert run(sympy_bela, code) == run(sympy, code)


FRAME_CASES = [
    "(A.x + q*N.y) ^ (B.z - 2.5*A.y)",
    "(A.x + q*N.y) ^ (A.x + q*N.y)",
    "N.x ^ N.x",
    "(A.x + 0.5*B.y) ^ (N.z + A.x)",
    "express(A.x + q*B.y + N.z, N)",
    "express(A.x + q*B.y + N.z, B)",
    "express(A.x - A.x, N)",
    "(A.x + q*B.y).express(A)",
    "(A.x + q*B.y + N.z).to_matrix(B)",
    "(A.x + 2.0*B.y).to_matrix(N)",
    "(A.x + q*B.y).magnitude()",
    "(A.x + q*B.y).normalize()",
    "(3*N.x + 4*N.y).magnitude()",
    "(0*N.x).magnitude()",
    "(-2*N.x + N.y + 2*N.z).magnitude()",
    "(3*N.x + 4*N.y).angle_between(4*N.x - 3*N.y)",
    "(3*N.x + 4*N.y).angle_between(3*N.x + 4*N.y)",
    "(3*N.x + 4*N.y).angle_between(-3*N.x - 4*N.y)",
    "(3*N.x + 4*N.y).angle_between(N.x + 2*N.y + 3*N.z)",
    "simp: (A.x + q*B.y) ^ N.z",
    "simp: express(A.x, N)",
    "simp: (A.x + q*B.y).to_matrix(N)",
]


def run_frames(M, code):
    vector = importlib.import_module(M.__name__ + ".physics.vector")
    Vector = vector.Vector
    q = vector.dynamicsymbols("q")
    N = vector.ReferenceFrame("N")
    A = N.orientnew("A", "Axis", (q, N.z))
    B = A.orientnew("B", "Axis", (M.Symbol("r"), A.x))
    env = {"M": M, "N": N, "A": A, "B": B, "q": q, "express": vector.express}

    def norm(value):
        if isinstance(value, Vector):
            return [(M.srepr(mat), frame.name) for mat, frame in value.args]
        return M.srepr(value)

    mode, _, expr = code.rpartition(": ")
    try:
        if mode == "simp":
            Vector.simp = True
            try:
                return norm(eval(expr, env))
            finally:
                Vector.simp = False
        if mode == "unevaluated":
            with M.evaluate(False):
                return norm(eval(expr, env))
        return norm(eval(expr, env))
    except (TypeError, ValueError) as error:
        return type(error).__name__, str(error)


@pytest.mark.parametrize("code", FRAME_CASES)
def test_vector_frames(code):
    assert run_frames(sympy_bela, code) == run_frames(sympy, code)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_actual_physics_vectors(lib):
    root = import_compat(lib)
    physics = importlib.import_module(f"{lib}.physics.vector")
    N = physics.ReferenceFrame("N")
    A = physics.ReferenceFrame("A")
    A.orient_axis(N, N.z, root.pi / 2)
    value = 3 * N.x + 4 * N.y
    assert value.magnitude() == 5
    assert str(inspect.signature(physics.Vector.magnitude)) == "(self)"
    assert str(inspect.signature(value.magnitude)) == "()"
    assert value.normalize().magnitude() == 1
    assert (3 * N.x + 4 * A.x).magnitude() == 5
    assert physics.Vector(0).magnitude() == 0


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_canonical_vector_and_matrix_dot_domains(lib):
    root = import_compat(lib)
    physics = importlib.import_module(f"{lib}.physics.vector")
    vector = importlib.import_module(f"{lib}.vector")
    N = vector.CoordSys3D("N")
    assert physics.Vector.magnitude(3 * N.i + 4 * N.j) == 5
    assert physics.Vector.magnitude(root.Matrix([3, 4, 0])) == 5
    assert physics.Vector.magnitude(root.Matrix([[3, 4, 0]])) == 5
    assert physics.Vector.magnitude(root.Matrix([root.I])) == root.I
