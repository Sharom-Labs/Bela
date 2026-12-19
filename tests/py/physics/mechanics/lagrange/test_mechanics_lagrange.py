"""Live oracle coverage for constrained Lagrange equations and linearization."""

import ast
import importlib
import inspect
from types import SimpleNamespace

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat

CODES = [
    "lm.q",
    "lm.u",
    "lm.bodies",
    "lm.loads",
    "lm.forcelist",
    "lm.mass_matrix",
    "lm.mass_matrix_full",
    "lm.forcing",
    "lm.forcing_full",
    "lm.rhs()",
    "lm.solve_multipliers()",
    "lm._form_eoms()",
    "formed.mass_matrix",
    "formed.mass_matrix_full",
    "formed.forcing",
    "formed.forcing_full",
    "formed.rhs()",
    'formed.rhs("LU")',
    'formed.rhs("GE")',
    "formed.solve_multipliers()",
    "formed.linearize(q_ind=[q1,q2],qd_ind=[d1,d2])",
    "formed.linearize(q_ind=[q1,q2],qd_ind=[d1,d2],A_and_B=True)",
    "formed.linearize(q_ind=[q1,q2],qd_ind=[d1,d2],A_and_B=True,simplify=True)",
    "formed.linearize(q_ind=[q1,q2],qd_ind=[d1,d2],op_point={q1:0,q2:0,d1:0,d2:0})",
    "formed.to_linearizer()",
    "formed.to_linearizer(q_ind=[q1],qd_ind=[d1,d2])",
    "formed.to_linearizer(q_ind=[q1,q2],qd_ind=[d1])",
    "con.form_lagranges_equations()",
    "conformed.mass_matrix",
    "conformed.mass_matrix_full",
    "conformed.forcing",
    "conformed.forcing_full",
    "conformed.rhs()",
    "conformed.solve_multipliers()",
    'conformed.solve_multipliers(sol_type="Matrix")',
    'conformed.solve_multipliers(sol_type="bad")',
    "conformed.solve_multipliers(op_point=3)",
    "conformed.solve_multipliers(op_point={q1:0,q2:l,d1:0,d2:0})",
    'conformed.solve_multipliers(op_point=[{q1:0},{q2:l,d1:0,d2:0}],sol_type="Matrix")',
    "conformed.linearize(q_ind=[q1],q_dep=[q2],qd_ind=[d1],qd_dep=[d2])",
    "conformed.linearize(q_ind=[q1],q_dep=[q2],qd_ind=[d1],qd_dep=[d2],A_and_B=True,op_point={q1:0,q2:l,d1:0,d2:0})",
    "conformed.to_linearizer(q_ind=[q1,q2],qd_ind=[d1,d2])",
    "nonhol.form_lagranges_equations()",
    "nonholformed.mass_matrix_full",
    "nonholformed.forcing_full",
    "forced.form_lagranges_equations()",
    "forcedformed.forcing",
    "forcedformed.rhs()",
    "LagrangesMethod(L,q1)",
    "LagrangesMethod(L,[a])",
    "LagrangesMethod(L,[q1,q1])",
    "LagrangesMethod(L,[q1,q2],forcelist=3)",
    "LagrangesMethod(L,[q1,q2],frame=3)",
    "(LagrangesMethod(L,[q1,q2],forcelist=0,frame=0).loads)",
    "lin.permutation_matrix([q1,q2],[q2,q1])",
    "lin.permutation_matrix(M.Matrix([q1,q2]),M.Matrix([q2,q1]))",
    "lin.permutation_matrix([q1],[q2])",
    "lin.permutation_matrix([q1,q1],[q1])",
    "lin.permutation_matrix([],[])",
    "conformed.solve_multipliers(sol_type=None)",
    'formed.solve_multipliers(op_point=3,sol_type="bad")',
]


def namespace(M, code):
    mech = importlib.import_module(M.__name__ + ".physics.mechanics")
    lin = importlib.import_module(M.__name__ + ".physics.mechanics.linearize")
    q1, q2, f = mech.dynamicsymbols("q1 q2 f")
    t = mech.dynamicsymbols._t
    d1 = q1.diff(t)
    d2 = q2.diff(t)
    m, k, l = M.symbols("m k l", positive=True)
    a = M.Symbol("a")
    L = m * (d1**2 + d2**2) / 2 - k * (q1**2 + q2**2) / 2 + f * q1
    scope = vars(mech) | locals()
    # Construct a fresh model for each case, but do not form equations on the
    # other models before evaluating a case that never uses them.
    names = {
        node.id for node in ast.walk(ast.parse(code)) if isinstance(node, ast.Name)
    }
    for prefix, kwargs in (
        ("", {}),
        ("con", {"hol_coneqs": [q1**2 + q2**2 - l**2]}),
        ("nonhol", {"nonhol_coneqs": [d2 - q1 * d1]}),
        ("forced", {}),
    ):
        unformed = prefix or "lm"
        formed = prefix + "formed"
        if not names.intersection((unformed, formed)):
            continue
        if prefix == "forced":
            N = mech.ReferenceFrame("N")
            P = mech.Point("P")
            P.set_vel(N, d1 * N.x + d2 * N.y)
            kwargs = {"forcelist": [(P, f * N.y)], "frame": N}
        for name in (unformed, formed):
            if name in names:
                obj = mech.LagrangesMethod(L, [q1, q2], **kwargs)
                if name == formed:
                    obj.form_lagranges_equations()
                scope[name] = obj
    return scope


def norm(v, M):
    if isinstance(v, dict):
        return {str(k): norm(x, M) for k, x in v.items()}
    if isinstance(v, (tuple, list)):
        return type(v).__name__, [norm(x, M) for x in v]
    if isinstance(v, (bool, str, int)) or v is None:
        return type(v).__name__, v
    return M.srepr(v), str(v)


@pytest.mark.parametrize("code", CODES)
def test_lagrange_oracle(code):
    def run(M):
        try:
            return norm(eval(code, namespace(M, code)), M)
        except (
            ValueError,
            TypeError,
            AttributeError,
            NotImplementedError,
            IndexError,
        ) as error:
            return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")

    assert run(sympy_bela) == run(sympy)


def test_linearize_rejects_forcing_derivatives():
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        q, f = mech.dynamicsymbols("q f")
        t = mech.dynamicsymbols._t
        lm = mech.LagrangesMethod(q.diff(t) ** 2 / 2 + q * (f + f.diff(t)), [q])
        lm.form_lagranges_equations()
        try:
            lm.to_linearizer(q_ind=[q], qd_ind=[q.diff(t)])
        except ValueError as error:
            return type(error).__name__, str(error)
        return None

    assert run(sympy_bela) == run(sympy)


def spring_system(lib, constrained=False, force=None):
    root = import_compat(lib)
    mechanics = importlib.import_module(f"{lib}.physics.mechanics")
    q1, q2 = mechanics.dynamicsymbols("q1 q2")
    t = mechanics.dynamicsymbols._t
    mass, stiffness, load = root.symbols("mass stiffness load", nonzero=True)
    qs = [q1, q2] if constrained else [q1]
    lagrangian = sum(mass * q.diff(t) ** 2 / 2 - stiffness * q**2 / 2 for q in qs)
    kwargs = {"hol_coneqs": [q2]} if constrained else {}
    if force:
        N = mechanics.ReferenceFrame("N")
        if force == "point":
            obj = mechanics.Point("P")
            obj.set_vel(N, q1.diff(t) * N.x)
            vector = load * N.x
        else:
            obj = mechanics.ReferenceFrame("A")
            obj.set_ang_vel(N, q1.diff(t) * N.z)
            vector = load * N.z
        kwargs.update(frame=N, forcelist=[(obj, vector)])
    actual = mechanics.LagrangesMethod(lagrangian, qs, **kwargs)
    return root, mechanics, actual, mass, stiffness, load, q1, q2, t


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("constrained", [False, True])
@pytest.mark.parametrize("force", [None, "point", "frame"])
def test_spring_equations_and_eom(lib, constrained, force):
    root, mechanics, actual, mass, stiffness, load, q1, q2, t = spring_system(
        lib, constrained, force
    )
    result = actual.form_lagranges_equations()
    first = mass * q1.diff(t, 2) + stiffness * q1 - (load if force else 0)
    entries = [first]
    if constrained:
        lam = mechanics.dynamicsymbols("lam1")
        entries.append(mass * q2.diff(t, 2) + stiffness * q2 + lam)
    assert result == root.Matrix(entries)
    assert actual.eom == result


def multiplier_fixture(lib):
    """The same scalar constrained system in both engines, as a receiver."""
    mechanics = importlib.import_module(f"{lib.__name__}.physics.mechanics")
    mass, gravity, lam = lib.symbols("m g lam")
    obj = SimpleNamespace(
        lam_vec=lib.Matrix([lam]),
        mass_matrix=lib.Matrix([[mass, -1]]),
        lam_coeffs=lib.Matrix([[-1]]),
        forcing=lib.Matrix([gravity]),
        _f_cd=lib.Matrix([0]),
    )
    return mechanics.LagrangesMethod.solve_multipliers, obj, mass, gravity


@pytest.mark.parametrize("kind", ["dict", "Matrix"])
@pytest.mark.parametrize("point", ["none", "dict", "iterable", "pairs"])
def test_solve_multipliers_operating_points(point, kind):
    results = []
    for lib in (sympy, sympy_bela):
        method, obj, mass, gravity = multiplier_fixture(lib)
        mapping = {
            "none": None,
            "dict": {mass: 2, gravity: 6},
            "iterable": [{gravity: 1}, {gravity: 6, mass: 2}],
            "pairs": [[(gravity, 1)], [(gravity, 6), (mass, 2)]],
        }[point]
        results.append(str(method(obj, mapping, kind)))
    assert results[0] == results[1]


@pytest.mark.parametrize("name", ["LagrangesMethod", "JointsMethod"])
@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([None], {}),
        ([42], {}),
        ([None, None, None], {}),
        ([None], {"unexpected": 1}),
    ],
)
def test_rhs_unbound_errors_and_signature(name, args, kwargs):
    def mechanics(root):
        return importlib.import_module(root + ".physics.mechanics")

    results = []
    for root in ("sympy", "sympy_bela"):
        fn = getattr(mechanics(root), name).rhs
        try:
            results.append(fn(*args, **kwargs))
        except (AttributeError, TypeError) as exc:
            results.append((type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")))
    assert results[0] == results[1]
    actual = getattr(mechanics("sympy_bela"), name).rhs
    expected = getattr(mechanics("sympy"), name).rhs
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_rhs_on_matrix_receiver(root):
    lib = import_compat(root)
    mechanics = importlib.import_module(root + ".physics.mechanics")
    data = SimpleNamespace(
        mass_matrix_full=lib.Matrix([[2, 0], [0, 3]]), forcing_full=lib.Matrix([4, 9])
    )
    assert mechanics.LagrangesMethod.rhs(data) == lib.Matrix([2, 3])
