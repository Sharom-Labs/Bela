"""System state transitions and all SymbolicSystem forms against SymPy."""

import importlib
import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


def norm(v, M):
    if isinstance(v, dict):
        return {str(k): norm(x, M) for k, x in v.items()}
    if isinstance(v, (tuple, list)):
        return type(v).__name__, [norm(x, M) for x in v]
    if isinstance(v, (bool, str, int)) or v is None:
        return type(v).__name__, v
    return M.srepr(v), str(v)


@pytest.mark.parametrize("form", [1, 2, 3, 4])
@pytest.mark.parametrize(
    "code",
    [
        "s.states",
        "s.coordinates",
        "s.speeds",
        "s.alg_con",
        "s.dyn_implicit_mat",
        "s.dyn_implicit_rhs",
        "s.comb_implicit_mat",
        "s.comb_implicit_rhs",
        "s.comb_explicit_rhs",
        "s.kin_explicit_rhs",
        "s.bodies",
        "s.loads",
        "s.compute_explicit_form()",
        "s.compute_explicit_form() or s.comb_explicit_rhs",
        "s.compute_explicit_form() or s.compute_explicit_form()",
        "s.dynamic_symbols()",
        "s.constant_symbols()",
    ],
)
def test_symbolic_system(form, code):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        q, u, f = mech.dynamicsymbols("q u f")
        m, k = M.symbols("m k", positive=True)
        if form in [1, 4]:
            s = mech.SymbolicSystem(
                [q, u],
                M.Matrix([u, (f - k * q) / m]),
                **(
                    {"coord_idxs": [0], "speed_idxs": [1], "bodies": [], "loads": []}
                    if form == 1
                    else {}
                ),
            )
        elif form == 2:
            s = mech.SymbolicSystem(
                [q],
                M.Matrix([u, f - k * q]),
                speeds=[u],
                mass_matrix=M.diag(1, m),
                alg_con=[1],
            )
        else:
            s = mech.SymbolicSystem(
                [q],
                M.Matrix([f - k * q]),
                speeds=[u],
                mass_matrix=M.Matrix([[m]]),
                coordinate_derivatives=M.Matrix([u]),
                alg_con=[0],
            )
        try:
            out = eval(code, locals())
        except (AttributeError, ValueError, TypeError, KeyError) as error:
            return type(error).__name__, str(error)
        if code in ["s.dynamic_symbols()", "s.constant_symbols()"]:
            return sorted(M.srepr(x) for x in out)
        return norm(out, M)

    assert run(sympy_bela) == run(sympy)


SYSTEM_CODES = [
    "s.q",
    "s.u",
    "s.q_ind",
    "s.u_ind",
    "s.q_dep",
    "s.u_dep",
    "s.u_aux",
    "s.kdes",
    "s.holonomic_constraints",
    "s.nonholonomic_constraints",
    "s.velocity_constraints",
    "s.frame.name",
    "s.fixed_point.name",
    "s.fixed_point.vel(s.frame).to_matrix(s.frame)",
    "s.bodies",
    "s.joints",
    "s.loads",
    "s.actuators",
    "s.eom_method",
    "s.mass_matrix",
    's.get_body("B").name',
    's.get_joint("J").name',
    's.get_body("missing")',
    "s.validate_system()",
    "s.validate_system(LagrangesMethod)",
    "s.form_eoms()",
    "s.form_eoms(LagrangesMethod)",
    "formed.mass_matrix",
    "formed.forcing",
    "formed.mass_matrix_full",
    "formed.forcing_full",
    "formed.rhs()",
    'formed.rhs("CRAMER")',
    "s.form_eoms(frame=N)",
    "s.form_eoms(LagrangesMethod,qs=[q])",
    "s.form_eoms(int)",
]


def system_outcome(lib, code, derivative_speed):
    ns = system_namespace(lib, derivative_speed)
    try:
        value = eval(code, ns)
    except (AttributeError, ValueError, TypeError, NotImplementedError) as error:
        outcome = type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    else:
        outcome = norm(value, lib)
    # norm records container kinds explicitly; JSON preserves sequence order
    # and sorting the mapping keys preserves the original dict equality.
    return json.dumps(outcome, sort_keys=True)


@pytest.fixture(scope="module")
def mechanics_references(stored_reference_store, request):
    cases = [
        (code, derivative) for code in SYSTEM_CODES for derivative in (False, True)
    ]
    answers = stored_reference_store.expected(
        "SymPy mechanics System getters, validation and equations of motion",
        {"cases": cases},
        lambda: [system_outcome(sympy, code, derivative) for code, derivative in cases],
        test=request.node.nodeid,
    )
    return dict(zip(cases, answers, strict=True))


@pytest.mark.parametrize("code", SYSTEM_CODES)
@pytest.mark.parametrize("derivative_speed", [False, True])
def test_system_oracle(code, derivative_speed, mechanics_references):
    assert (
        system_outcome(sympy_bela, code, derivative_speed)
        == mechanics_references[code, derivative_speed]
    )


def system_namespace(M, derivative_speed=False):
    mech = importlib.import_module(M.__name__ + ".physics.mechanics")
    q, u, f = mech.dynamicsymbols("q u f")
    t = mech.dynamicsymbols._t
    m, k, c = M.symbols("m k c", positive=True)
    A = mech.RigidBody("A", mass=m)
    B = mech.RigidBody("B", mass=m)
    N = A.frame
    j = mech.PrismaticJoint(
        "J", A, B, coordinates=q, speeds=q.diff(t) if derivative_speed else u
    )
    spring = mech.LinearSpring(k, mech.LinearPathway(A.masscenter, B.masscenter))
    s = mech.System.from_newtonian(A)
    s.add_joints(j)
    s.add_actuators(spring)
    formed = mech.System.from_newtonian(A)
    formed.add_joints(j)
    formed.add_actuators(spring)
    formed.form_eoms(mech.LagrangesMethod if derivative_speed else mech.KanesMethod)
    return vars(mech) | locals()


@pytest.mark.parametrize(
    "action",
    [
        "formed.add_coordinates(f)",
        "formed.add_coordinates(f,independent=False)",
        "formed.add_coordinates(f,q.diff(t),independent=[True])",
        "formed.add_coordinates(q)",
        "formed.add_speeds(f)",
        "formed.add_auxiliary_speeds(f)",
        "formed.add_kdes(-formed.kdes[0])",
        "formed.add_kdes(M.S.Zero)",
        "formed.add_kdes(0)",
        "formed.add_holonomic_constraints(q)",
        "formed.add_nonholonomic_constraints(u)",
        "formed.add_loads((B.masscenter,f*N.x))",
        "formed.add_bodies(B)",
        "formed.add_joints(j)",
        "formed.add_actuators(spring)",
        "formed.apply_uniform_gravity(-N.y)",
        "formed.q_ind=[]",
        "formed.q_dep=[f]",
        "formed.u_ind=[f]",
        "formed.u_dep=[f]",
        "formed.u_aux=[f]",
        "formed.kdes=[f]",
        "formed.holonomic_constraints=[f]",
        "formed.nonholonomic_constraints=[f]",
        "formed.velocity_constraints=[f]",
        "formed.velocity_constraints=None",
        "formed.bodies=[A]",
        "formed.loads=[]",
        "formed.actuators=[]",
        "formed.joints=[]",
    ],
)
def test_system_mutation(action):
    def run(M):
        ns = system_namespace(M)
        ns["M"] = M
        s = ns["formed"]
        error = None
        try:
            exec(action, ns)  # noqa: S102 - fixed oracle mutation cases above
        except (ValueError, TypeError, AttributeError) as e:
            error = type(e).__name__, str(e).replace("sympy_bela.", "sympy.")
        fields = [
            "q_ind",
            "q_dep",
            "u_ind",
            "u_dep",
            "u_aux",
            "kdes",
            "holonomic_constraints",
            "nonholonomic_constraints",
            "velocity_constraints",
        ]
        values = [norm(getattr(s, f), M) for f in fields]
        return (
            error,
            values,
            s.eom_method is None,
            [str(x) for x in s.bodies],
            [str(x) for x in s.joints],
            norm(s.loads, M),
            len(s.actuators),
        )

    assert run(sympy_bela) == run(sympy)


def system_module(root):
    return importlib.import_module(root + ".physics.mechanics.system")


@pytest.mark.parametrize(
    "owner,name,args,kw",
    [
        ("System", name, args, kw)
        for name in ("get_body", "get_joint")
        for args, kw in [
            ([], {}),
            ([None], {}),
            ([None, "x"], {}),
            ([None, "x", 1], {}),
            ([None], {"bad": 1}),
        ]
    ]
    + [
        ("System", "rhs", [], {}),
        ("System", "rhs", [None], {}),
        ("System", "rhs", [None, 1, 2], {}),
        ("System", "rhs", [None], {"bad": 1}),
        ("SymbolicSystem", "compute_explicit_form", [], {}),
        ("SymbolicSystem", "compute_explicit_form", [None], {}),
        ("SymbolicSystem", "compute_explicit_form", [None, 1], {}),
    ],
)
def test_unbound_method_errors(owner, name, args, kw):
    results = []
    for root in ("sympy", "sympy_bela"):
        try:
            method = getattr(getattr(system_module(root), owner), name)
            results.append(("ok", str(method(*args, **kw))))
        except (TypeError, AttributeError) as exc:
            results.append((type(exc).__name__, str(exc)))
    assert results[0] == results[1]


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_compute_explicit_form_only_swallows_attribute_error(root):
    error = RuntimeError("kin failure")

    class Receiver:
        _comb_explicit_rhs = None

        @property
        def kin_explicit_rhs(self):
            raise error

    obj = Receiver()
    with pytest.raises(RuntimeError) as caught:
        system_module(root).SymbolicSystem.compute_explicit_form(obj)
    assert caught.value is error and obj._comb_explicit_rhs is None


@pytest.mark.parametrize("case", ["explicit", "implicit", "empty"])
def test_constant_symbols_without_time(case):
    from tests.py.support.verified_sympy_bugs import corrected

    outcomes = []
    for root in ("sympy", "sympy_bela"):
        api = import_compat(root)
        x, a = api.symbols("x a")
        rhs = [api.S.Zero] if case == "empty" else [a]
        kwargs = {"mass_matrix": api.eye(1)} if case == "implicit" else {}
        system = system_module(root).SymbolicSystem([x], rhs, **kwargs)
        try:
            outcomes.append(
                ("ok", tuple(sorted(str(s) for s in system.constant_symbols())))
            )
        except KeyError as exc:
            outcomes.append(("KeyError", str(exc)))
    assert outcomes[1] == corrected(
        ("SymbolicSystem.constant_symbols", case), outcomes[0]
    )
    assert outcomes[1] == ("ok", () if case == "empty" else ("a",))
