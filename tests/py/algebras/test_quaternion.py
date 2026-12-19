"""``Quaternion`` (``sympy.algebras.quaternion``) against SymPy.

Each case is a source string evaluated over SymPy and over bela in the
same namespace; results compare by ``srepr`` and ``str``, recursively
inside tuples, and an error by its type and message.
"""

import json
import random
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def namespace(m):
    d = {}
    exec(f"from {m.__name__} import *", d)  # noqa: S102
    d["Quaternion"] = m.Quaternion
    d["w"], d["x"], d["y"], d["z"] = m.symbols("w:z")
    d["phi"] = m.Symbol("phi")
    d["theta"] = m.Symbol("theta", real=True)
    d["n"] = m.Symbol("n", integer=True)
    d["zc"] = m.Symbol("zc", complex=True)
    d["r"] = m.Symbol("r", real=True)
    d["nc"] = m.Symbol("nc", commutative=False)
    d["q"] = m.Quaternion(d["w"], d["x"], d["y"], d["z"])
    d["q1"] = m.Quaternion(1, 2, 3, 4)
    d["q0"] = m.Quaternion(0, 0, 0, 0)
    d["qr"] = m.Quaternion(*m.symbols("q:4", real=True))
    d["qc"] = m.Quaternion(3 + 4 * m.I, 2 + 5 * m.I, 0, 7 + 8 * m.I, real_field=False)
    d["M"] = m.Matrix(
        [
            [m.cos(d["phi"]), -m.sin(d["phi"]), 0],
            [m.sin(d["phi"]), m.cos(d["phi"]), 0],
            [0, 0, 1],
        ]
    )
    return d


NS = {sympy: namespace(sympy), sympy_bela: namespace(sympy_bela)}


def show(m, v):
    if isinstance(v, (list, tuple)):
        return type(v).__name__ + "(" + ", ".join(show(m, a) for a in v) + ")"
    if isinstance(v, (set, frozenset)):
        return "{" + ", ".join(sorted(show(m, a) for a in v)) + "}"
    if isinstance(v, (m.Basic, m.MatrixBase)):
        return m.srepr(v) + " | " + str(v)
    return repr(v)


def run(m, case):
    try:
        return show(m, eval(case, NS[m]))
    except Exception as e:  # noqa: BLE001
        return f"{type(e).__name__}: {e}"


# #30141 adopts sinc's removable-singularity expression. Keep every old
# input and pin its old reference result as well as the reviewed master
# result, rendered with the compatibility target's 1.14 printer.
EXP_MASTER = json.loads(
    Path(__file__).with_name("quaternion_exp_master.json").read_text()
)


def check(case):
    expected = run(sympy, case)
    if case in EXP_MASTER:
        adopted = EXP_MASTER[case]
        assert expected == adopted["sympy114"]
        expected = adopted["expected"]
    assert run(sympy_bela, case) == expected


CONSTRUCTION = [
    "q",
    "q1",
    "Quaternion()",
    "Quaternion(1)",
    "Quaternion(w, x+y, -y, z**2)",
    "Quaternion(1.5, 2, Rational(1, 3), sqrt(2))",
    "Quaternion(w, x, nc, z)",
    "Quaternion(1, 2, 3, 4, norm=-1)",
    "Quaternion(1, 2, 3, 4, norm=2)",
    "Quaternion(1, 2, 3, 4, norm=sqrt(30)).norm()",
    "Quaternion(w, x, y, z, norm=1).norm()",
    "Quaternion(w, x, y, z, norm=x).norm()",
    "q.func(*q.args)",
    "[Quaternion(w, x, y, z, norm=1), Quaternion(w, x, y, z)][0].norm()",
    "[Quaternion(w, x, y, z), Quaternion(w, x, y, z, norm=1)][0].norm()",
    "conjugate(Quaternion(w, x, y, z, norm=2)).norm()",
    "Tuple(Quaternion(w, x, y, z, norm=2))[0].norm()",
    "Quaternion(w, x, y, z, norm=2).subs(w, 1).norm()",
    "q.args",
    "(q.a, q.b, q.c, q.d)",
    "q.real_field",
    "qc.real_field",
    "q.is_commutative",
    "q1.is_number",
    "q.is_number",
    "q.is_zero",
    "q.is_real",
    "q == Quaternion(w, x, y, z)",
    "q == Quaternion(w, x, y, z, norm=1)",
    "q != q1",
    "hash(q) == hash(Quaternion(w, x, y, z))",
    "q.to_Matrix()",
    "q.to_Matrix(True)",
    "Quaternion.from_Matrix(q.to_Matrix())",
    "Quaternion.from_Matrix(q.to_Matrix(True))",
    "Quaternion.from_Matrix([1, 2])",
    "Quaternion.from_Matrix([])",
    "Quaternion.from_Matrix([1])",
    "Quaternion.from_Matrix([1, 2, 3])",
    "Quaternion.from_Matrix([1, 2, 3, 4])",
    "Quaternion.from_Matrix([1, 2, 3, 4, 5])",
    "Quaternion.from_Matrix(None)",
    "Quaternion.from_Matrix(42)",
    "q.product_matrix_left",
    "q.product_matrix_right",
    "Tuple(q, x)",
    "Add(q, x)",
    "Mul(2, q)",
    "Pow(q, 2)",
]

PRINTING = [
    "str(q)",
    "str(Quaternion(w, x+y, -y, z**2))",
    "str(Quaternion(-1, Rational(1, 2), x*y, -2*x))",
    "str(Quaternion(sin(x), cos(x)**2, 1/x, x**y))",
    "str(x + q)",
    "srepr(q1)",
    "latex(q)",
    "latex(Quaternion(w, x+y, -y, z**2))",
    "latex(Quaternion(-1, Rational(1, 2), x*y, -2*x))",
    "latex(Quaternion(sin(x), cos(x)**2, 1/x, x**y))",
]

ARITHMETIC = [
    "q + 1",
    "q + x",
    "x + q",
    "q + I",
    "q + 2.5",
    "q - x",
    "Quaternion(1, 2, 3, 4, real_field=False) - 1",
    "x - q",
    "1 - q",
    "q - q1",
    "-q1",
    "q*q",
    "q*q1",
    "q1*q",
    "x*q",
    "q*x",
    "2*q",
    "q*2",
    "I*q",
    "q*I",
    "zc*qr",
    "qr*zc",
    "q/2",
    "q/x",
    "x/q",
    "2/q",
    "q1/q",
    "q/q1",
    "q**3",
    "q**0",
    "q**-1",
    "q1**0",
    "q1**5",
    "q1**Rational(1, 2)",
    "q1**x",
    "q.pow(-0.5)",
    "q.pow(x)",
    "2**q1",
    "x**q1",
    "q.mul(q1)",
    "q.mul(2)",
    "q.add(q1)",
    "q.add(x)",
    "Quaternion._generic_mul(x, q)",
    "Quaternion._generic_mul(q, I)",
    "nc + q",
    "q * nc",
    "nc * q",
    "(Quaternion(*symbols('a:d')) * Quaternion(w, x, y, z, norm=1)).norm()",
    "(Quaternion(w, x, y, z, norm=1) * q1).norm()",
    "Quaternion(0.5, 0.5, 0.5, 0.5) * Quaternion(1.5, 0, 2.5, 0)",
    "Quaternion(0.5, 0.5, 0.5, 0.5) * 0.1",
]

METHODS = [
    "q1.inverse()",
    "qc.inverse()",
    "Quaternion(w, x, y, z, norm=1).inverse()",
    "q1.norm()",
    "qr.norm()",
    "Quaternion(0.5, 0.5, 0.5, 0.5).norm()",
    "Quaternion(cos(x), sin(x), 0, 0).norm()",
    "q1.normalize()",
    "conjugate(q1)",
    "conjugate(qc)",
    "q.exp()",
    "Quaternion(0, 1, 0, 0).exp()",
    "q.log()",
    "q1.pow_cos_sin(x)",
    "q.pow_cos_sin(3)",
    "q0.axis()",
    "q.index_vector()",
    "q1.mensor()",
    "q.mensor()",
    "q.diff(x)",
    "diff(Quaternion(x, x**2, sin(x), x*y), x)",
    "diff(Quaternion(x, x**2, sin(x), x*y), x, 2)",
    "Quaternion(x, x, x, x).diff(x, y)",
    "q.subs(x, 1)",
    "q.subs({x: y, y: x})",
    "Quaternion(x, 0, 0, 0, norm=x).subs(x, 2)",
    "Quaternion(1, 2, 3, x, norm=sqrt(30)).subs(x, 5)",
    "Quaternion(1/sqrt(2), 0, 0, 1/sqrt(2)).evalf(5)",
    "Quaternion(1, 2, 3, 4).exp().evalf()",
    "Quaternion(pi, x, E, 1).evalf(20)",
    "trigsimp(Quaternion(sin(x)**2 + cos(x)**2, 0, 0, 0))",
    "simplify(Quaternion(sin(x)**2 + cos(x)**2, x*(x+1) - x**2, 0, 0))",
    "expand(Quaternion((x+1)**2, 0, 0, 0))",
    "Quaternion(x, 0, 0, 0).scalar_part()",
    "Quaternion(x, 0, 0, 0).vector_part()",
    "Quaternion(x, 0, 0, 0).norm()",
    "Quaternion(x, 0, 0, 0).is_pure()",
    "Quaternion(x, 0, 0, 0).is_zero_quaternion()",
    "Quaternion(x, 0, 0, 0).angle()",
    "Quaternion(x, 0, 0, 0).mensor()",
    "Quaternion(x, 0, 0, 0).to_Matrix()",
    "Quaternion(0, sin(x), cos(x), 0).scalar_part()",
    "Quaternion(0, sin(x), cos(x), 0).vector_part()",
    "Quaternion(0, sin(x), cos(x), 0).norm()",
    "Quaternion(0, sin(x), cos(x), 0).is_pure()",
    "Quaternion(0, sin(x), cos(x), 0).is_zero_quaternion()",
    "Quaternion(0, sin(x), cos(x), 0).angle()",
    "Quaternion(0, sin(x), cos(x), 0).mensor()",
    "Quaternion(0, sin(x), cos(x), 0).to_Matrix()",
]

TESTS = [
    "q.is_pure()",
    "(q - Quaternion.from_Matrix(q.to_Matrix())).is_zero_quaternion()",
    "Quaternion.arc_coplanar(q1, q0)",
    "Quaternion.vector_coplanar(q0, Quaternion(0, 4, 6, 8), q1)",
    "q0.parallel(q1)",
    "q0.orthogonal(q1)",
]

ROTATIONS = [
    "q.to_axis_angle()",
    "q1.to_rotation_matrix((1, 1, 1), homogeneous=False)",
    "q.to_rotation_matrix()",
    "q.to_rotation_matrix(homogeneous=False)",
    "q.to_rotation_matrix((x, y, z), homogeneous=False)",
    "simplify(q.to_rotation_matrix(homogeneous=False) * q.norm()**2)",
    "Quaternion.from_axis_angle((x, y, z), phi)",
    "Quaternion.from_axis_angle((1, 1, 1), 0.75)",
    "Quaternion.from_axis_angle((1.0, 2, 0), x)",
    "Quaternion.from_rotation_matrix(M)",
    "Quaternion.from_rotation_matrix(q1.to_rotation_matrix())",
    "Quaternion.from_rotation_matrix(Matrix([[1, 0, 0], [0, 0, -1], [0, 1, 0]]))",
    "Quaternion.rotate_point((x, y, z), q1)",
    "Quaternion.rotate_point((1, 2, 3), ((0, 0, 1), pi/2))",
    "Quaternion.rotate_point((x, 0, 0), ((0, 1, 0), phi))",
    "Quaternion.rotate_point((1, 2, 3), Quaternion(1))",
]

EULER = [
    "Quaternion.from_euler((phi, 0, 0), 'zyz')",
    "Quaternion.from_euler((x, y, z), 'xyz')",
    "Quaternion.from_euler((x, y, z), 'XYZ')",
    "Quaternion.from_euler((x, y, z), 'zxz')",
    "q.to_euler('zxy')",
    "q.to_euler('ZXY')",
    "q.to_euler('zyz')",
    "q.to_euler('zyz', False, True)",
    "q.to_euler('xyz', False, False)",
    "q.to_euler('XYZ', True, True)",
    "q1.to_euler('xyx')",
    "q1.to_euler('xyz', False, True)",
    "Quaternion(1, 0, 0, 0).to_euler('zyz')",
    "Quaternion(0, 1, 0, 0).to_euler('xyz')",
    "q0.to_euler('xyz')",
    "q1.to_euler('xxz')",
    "q1.to_euler('xYz')",
    "q1.to_euler('xy')",
    "q1.to_euler('xwz')",
    "q1.to_euler(1)",
    "Quaternion.from_euler((1, 2), 'xyz')",
]


@pytest.mark.parametrize(
    "case",
    CONSTRUCTION + PRINTING + ARITHMETIC + METHODS + TESTS + ROTATIONS + EULER,
)
def test_quaternion(case):
    check(case)


def _random_cases(n):
    rng = random.Random(1593)
    atoms = ["0", "1", "-1", "2", "-3", "Rational(1, 2)", "x", "y", "-x", "x*y", "2*y"]

    def quat():
        return "Quaternion(" + ", ".join(rng.choice(atoms) for _ in range(4)) + ")"

    ops = [
        "{0}*{1}",
        "{0} + {1}",
        "{0} - {1}",
        "{0}.inverse()",
        "{0}.normalize()",
        "{0}.norm()",
        "{0}**2",
        "{0}**-1",
        "{0}.exp()",
        "{0}.log()",
        "{0}.to_rotation_matrix()",
        "{0}.to_axis_angle()",
        "{0}.angle()",
        "{0}.axis()",
        "Quaternion.rotate_point((1, x, 2), {0})",
        "{0}.to_euler('zyx')",
        "{0}.to_euler('XZX', False, True)",
        "x*{0}*{1}",
    ]
    return [rng.choice(ops).format(quat(), quat()) for _ in range(n)]


@pytest.mark.parametrize("case", _random_cases(80))
def test_random(case):
    check(case)


@pytest.mark.parametrize(
    "src",
    [
        "Quaternion(x, 2*x, 3, x**2).integrate((x, 0, 1))",
        "Quaternion(1, x, x, x).integrate(x, (x, 1, 2))",
        "Quaternion(1, 2, 3, 4).integrate(x)",
        "Quaternion(1, 2, 3, 4).integrate((x, 0, 1))",
        "Quaternion(0, 0, 0, 0).integrate(x)",
        "Quaternion(0, 0, 0, 0).integrate((x, 0, 1))",
        "Quaternion(x, x**2, 0, 1).integrate(x)",
        "Quaternion(x, x**2, 0, 1).integrate((x, 0, 1))",
    ],
)
def test_integrate_as_sympy(src):
    def run(mod):
        ns = {"Quaternion": mod.Quaternion, "x": mod.Symbol("x")}
        return mod.srepr(eval(src, ns))

    assert run(sympy_bela) == run(sympy)


COPY_PICKLE_METHODS = [
    "scalar_part",
    "vector_part",
    "norm",
    "is_pure",
    "is_zero_quaternion",
    "angle",
    "mensor",
    "to_Matrix",
]


def _outcome(call):
    try:
        result = call()
        return type(result).__name__, str(result)
    except Exception as exc:  # noqa: BLE001 - compare exact source errors
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("method", COPY_PICKLE_METHODS)
@pytest.mark.parametrize(
    "args",
    [((1, 2, 2, 0), {"norm": 3}), ((1, 2, 3, 4), {"real_field": False})],
    ids=["norm", "real_field_false"],
)
def test_copy_and_pickle(args, method):
    import copy
    import pickle

    def run(lib):
        q = lib.Quaternion(*args[0], **args[1])
        out = []
        copies = [copy.copy, copy.deepcopy]
        copies += [
            lambda q, p=p: pickle.loads(pickle.dumps(q, protocol=p)) for p in range(6)
        ]
        for clone in copies:
            try:
                other = clone(q)
                assert other == q
                out.append(
                    (
                        other is q,
                        other.real_field,
                        str(other.norm()),
                        _outcome(lambda other=other: getattr(other, method)()),
                    )
                )
            except Exception as exc:  # noqa: BLE001 - compare exact source errors
                out.append((type(exc).__name__, str(exc)))
        return out

    assert run(sympy_bela) == run(sympy)
