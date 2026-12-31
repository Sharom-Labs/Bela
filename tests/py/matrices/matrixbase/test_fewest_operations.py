"""`jacobian` and `hessian` with `bela={"minimize": "operations"}`."""

import pytest

import sympy_bela.sympy as s
from sympy_bela.core.cache import clear_cache
from sympy_bela.sympy import cos, exp, hessian, sin, sqrt, tanh

FEWEST = {"minimize": "operations"}
q = s.symbols("q0:4")
x, y, z, w = q
R = sqrt(x**2 + y**2 + z**2)
t = s.Symbol("t")
u, v = s.Function("u")(t), s.Function("v")(t)

VECTORS = {
    "planar arm": ([sum(f(sum(q[: i + 1])) for i in range(4)) for f in (cos, sin)], q),
    "spherical": ([R, s.acos(z / R), s.atan2(y, x)], (x, y, z)),
    "nested": ([tanh(x * tanh(x * y + z) + y * tanh(x - z)), exp(x * y) / R], (x, y, z)),
    "functions of time": ([sin(u + v) * u, u.diff(t) * cos(u + v)], (u, v)),
    "names of cse": ([sin(z * w) + z * w], s.symbols("x0 x1")),
}
SCALARS = {
    "distances": (1 / R - 1 / (R + 1) ** 6, (x, y, z)),
    "nested": (tanh(x * tanh(x * y + z) + y * tanh(x - z)) ** 2, (x, y, z)),
    "polynomial": (x**3 * y + x * y**2 * z - z**4, (x, y, z)),
    "functions of time": (sin(u + v) * u * v, (u, v)),
}


def operations(m):
    replacements, (reduced,) = s.cse(m)
    return sum(e.count_ops() for _, e in replacements) + sum(e.count_ops() for e in reduced)


def assert_equal_values(a, b):
    assert a.shape == b.shape and type(a) is type(b)
    symbols = sorted(a.free_symbols | b.free_symbols, key=str)
    for shift in (3, 5):
        point = {p: s.Rational(shift + 2 * i, 7) for i, p in enumerate(symbols)}
        for left, right in zip(a, b, strict=True):
            left, right = (
                e.subs({u: s.Rational(shift, 9), v: s.Rational(2, shift)}).subs(point).doit()
                for e in (left, right)
            )
            assert abs((left - right).evalf(20)) < 1e-15


@pytest.mark.parametrize("name", VECTORS)
def test_jacobian_has_the_same_value_and_no_more_operations(name):
    f, variables = VECTORS[name]
    for matrix in (s.Matrix(f), s.ImmutableMatrix([f]), s.SparseMatrix(f)):
        normal = matrix.jacobian(variables)
        fewest = matrix.jacobian(variables, bela=FEWEST)
        assert_equal_values(normal, fewest)
        assert operations(s.Matrix(fewest)) <= operations(s.Matrix(normal))
        assert matrix.jacobian(variables, bela={}) == normal


@pytest.mark.parametrize("name", SCALARS)
def test_hessian_has_the_same_value_and_no_more_operations(name):
    f, variables = SCALARS[name]
    for constraints in ([], [variables[0] * variables[1] - 1]):
        normal = hessian(f, variables, constraints)
        fewest = hessian(f, variables, constraints, bela=FEWEST)
        assert_equal_values(normal, fewest)
        assert fewest.is_symmetric()
        assert operations(fewest) <= operations(normal)


def test_each_form_is_chosen_where_it_is_cheaper():
    nested, separate = s.Matrix(VECTORS["spherical"][0]), s.Matrix([sin(x) * exp(x), y])
    normal, fewest = (nested.jacobian([x, y, z], bela=b) for b in (None, FEWEST))
    assert operations(fewest) < operations(normal)
    assert separate.jacobian([x, y], bela=FEWEST) == separate.jacobian([x, y])
    f, variables = SCALARS["distances"]
    assert operations(hessian(f, variables, bela=FEWEST)) < operations(hessian(f, variables))
    assert s.simplify(fewest - normal) == s.zeros(3, 3)


@pytest.mark.parametrize("derivative", [s.Matrix([x * y]).jacobian, lambda v, **kw: hessian(x * y, v, **kw)])
def test_other_options_are_errors(derivative):
    with pytest.raises(ValueError, match="'minimize' must be 'operations', not 'x'"):
        derivative([x, y], bela={"minimize": "x"})
    with pytest.raises(TypeError, match=r"unknown bela option: maximize \(allowed: minimize\)"):
        derivative([x, y], bela={"maximize": "operations"})
    with pytest.raises(TypeError, match="mapping"):
        derivative([x, y], bela="operations")


def fewest_jacobian():
    return s.Matrix(VECTORS["spherical"][0]).jacobian([x, y, z], bela=FEWEST)


def test_the_next_cse_is_the_computed_one():
    known = s.cse(fewest_jacobian())
    clear_cache()
    assert s.cse(fewest_jacobian().copy()) == known


def test_a_changed_matrix_gets_its_own_cse():
    m = fewest_jacobian()
    m[0, 0] = sin(x * y) + x * y
    changed = s.cse(m)
    clear_cache()
    assert changed == s.cse(m)
    replacements, (reduced,) = changed
    assert reduced[0, 0].subs(replacements[::-1]) == sin(x * y) + x * y


@pytest.mark.parametrize(
    "options",
    [
        {"symbols": s.symbols("a1:60")},
        {"order": "none"},
        {"ignore": [x]},
        {"optimizations": "basic"},
        {"postprocess": lambda replacements, reduced: (len(replacements), reduced)},
    ],
    ids=lambda options: next(iter(options)),
)
def test_other_arguments_of_cse_are_respected(options):
    m = fewest_jacobian()
    after = s.cse(m, **options)
    clear_cache()
    assert after == s.cse(m, **options)
