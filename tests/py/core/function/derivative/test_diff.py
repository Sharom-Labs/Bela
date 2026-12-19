"""Differentiation against SymPy."""

import hashlib
import json
import random
from pathlib import Path

import pytest
import sympy
import sympy_bela as _extensions
import sympy_bela._engine_tools
import sympy_bela._interop
import sympy_bela.sympy as s
from module_namespace import public
from reference_outcome import expected_outcome
from sympy_interop import POINT, close, evaluate, random_program
from sympy_bela.sympy.core.numbers import ComplexInfinity, NaN
from workloads import backends, kinematic_chain


def sympy_value(e, values) -> complex:
    return complex(e.subs(values).evalf())


def programs():
    rng = random.Random(7)
    return [random_program(rng, 4) for _ in range(150)]


@pytest.mark.parametrize("prog", programs())
def test_derivatives_match_sympy(prog):
    ours = evaluate(prog, s)
    theirs = evaluate(prog, sympy)
    if any(
        isinstance(n, (ComplexInfinity, NaN))
        for n in _extensions._engine_tools.post_order([ours])
    ):
        return
    point = {sympy.Symbol(k): v for k, v in POINT.items()}
    for var in "xyz":
        d_ours = _extensions._interop.to_sympy_package(s.diff(ours, s.Symbol(var)))
        d_theirs = sympy.diff(theirs, sympy.Symbol(var))
        a, b = sympy_value(d_ours, point), sympy_value(d_theirs, point)
        assert close(a, b), f"d/d{var} of {ours}: {a} vs {b}"


def test_diff_api():
    x, y = s.symbols("x y")
    assert s.diff(x**3, x) == 3 * x**2
    assert s.diff(x**3, x, 2) == 6 * x
    assert s.diff(x**2 * y**2, x, y) == 4 * x * y
    assert (x**3).diff(x, 3) == 6
    with pytest.raises(ValueError):
        s.diff(x, x + 1)
    assert s.diff(x**2) == 2 * x  # the only free symbol, as in SymPy
    with pytest.raises(ValueError):
        s.diff(x * y)


def test_algebraic_subs():
    x, y, a, b, c = s.symbols("x y a b c")
    assert (a + b + c).subs(b + c, x) == a + x
    assert (x**4).subs(x**2, y) == y**2
    assert (x + y).subs({x: y, y: x}, simultaneous=True) == x + y
    f, g = s.Function("f"), s.Function("g")
    assert (f(x) + f(y)).subs(f, g) == g(x) + g(y)


def test_subs():
    x, y = s.symbols("x y")
    assert (x + y).subs(y, -x) == 0
    assert (s.sin(x) * y).subs({x: 0}) == 0
    assert (x + y).xreplace({x + y: 1}) == 1
    assert _extensions._engine_tools.xreplace([x, x * y], {x: 2}) == [2, 2 * y]


@pytest.mark.parametrize("mode", ["forward", "reverse", "auto"])
def test_kinematic_jacobian_matches_sympy(mode, sympy_reference):
    inputs, outputs = kinematic_chain.build(backends.sympy_bela(), joints=3)
    rng = random.Random(3)
    values = {x: rng.uniform(0.2, 1.2) for x in inputs}
    # Workload helpers live outside this test module; changing them must also
    # invalidate the oracle. All three differentiation modes share one oracle.
    case = {
        "workload": [
            hashlib.sha256(Path(module.__file__).read_bytes()).hexdigest()
            for module in (kinematic_chain, backends)
        ],
        "joints": 3,
        "values": [(x.name, v) for x, v in values.items()],
    }

    def reference():
        sp_inputs, sp_outputs = kinematic_chain.build(backends.sympy(), joints=3)
        sp_jac = sympy.Matrix(sp_outputs).jacobian(sp_inputs)
        sp_values = {sympy.Symbol(x.name): v for x, v in values.items()}
        # Compile the independent symbolic Jacobian once, sharing repeated
        # subexpressions. Avoid both repeated symbolic substitution and evalf's
        # recursive re-evaluation of a large shared expression graph.
        evaluate_reference = sympy.lambdify(
            sp_inputs, sp_jac.tolist(), modules="math", cse=True, docstring_limit=0
        )
        numeric = evaluate_reference(*(sp_values[x] for x in sp_inputs))
        return json.dumps(numeric, allow_nan=False)

    def evaluate():
        jac = _extensions._engine_tools.jacobian(outputs, inputs, mode=mode)
        return [_extensions._engine_tools.evaluate_floats(row, values) for row in jac]

    got = sympy_reference.measure("sympy_bela", [case, mode], evaluate)
    expected = json.loads(sympy_reference.expected(case, reference))
    assert len(got) == len(expected)
    for i, (row, reference_row) in enumerate(zip(got, expected, strict=True)):
        assert len(row) == len(reference_row)
        for j, (v, want) in enumerate(zip(row, reference_row, strict=True)):
            assert abs(v - want) <= 1e-9 * max(1.0, abs(want)), (i, j, v, want)


def test_evaluate_requires_all_symbols():
    x, y = s.symbols("x y")
    assert _extensions._engine_tools.evaluate_floats([x * y], {x: 2.0, y: 4.0}) == [8.0]
    with pytest.raises(ValueError, match="no value for symbol y"):
        _extensions._engine_tools.evaluate_floats([x * y], {x: 2.0})


def test_evaluate_keys_values_by_symbol_not_name():
    x = s.Symbol("x")
    xp = s.Symbol("x", positive=True)
    assert _extensions._engine_tools.evaluate_floats([x - xp], {x: 1.0, xp: 5.0}) == [
        -4.0
    ]
    with pytest.raises(ValueError, match="no value for symbol x"):
        _extensions._engine_tools.evaluate_floats([x - xp], {x: 1.0})
    with pytest.raises(ValueError, match="no value for symbol x"):
        _extensions._engine_tools.evaluate_floats([x - s.Dummy("x")], {x: 1.0})


SYMBOLIC_DIFF_CASES = [
    "str(diff(x*sin(x), (x, n)))",
    "str(diff(x*y*f(x), (x, n)))",
    "str(diff(x*y, [x, y]))",
    "(cos(x)*sin(y)).diff([[x, y], 2])",
    "diff(sqrt((a + b*t)**2 + (c + z*t)**2), t, 2, simplify=False)",
    "sqrt((a + b*t)**2 + (c + z*t)**2).diff(t, 2, simplify=False)",
    "Derivative(sqrt(a + t**2), (t, 3), evaluate=True, simplify=False)",
]


@pytest.mark.parametrize("src", SYMBOLIC_DIFF_CASES)
def test_symbolic_order_array_and_unsimplified_diff(src, sympy_reference):
    def run(M):
        ns = public(M)
        ns.update({str(v): v for v in M.symbols("a b c t x y z")})
        ns.update(n=M.Symbol("n", integer=True), f=M.Function("f"))
        try:
            return M.srepr(eval(src, ns))
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}: {e}"

    expected = expected_outcome(sympy_reference, src, lambda: run(sympy))
    assert run(s) == expected
