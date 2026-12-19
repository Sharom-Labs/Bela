"""Native Kane equations compared with freshly built SymPy model results."""

import ast
import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CODES = [
    "km.q",
    "km.u",
    "km.kindiffdict()",
    "km.mass_matrix_kin",
    "km.forcing_kin",
    "km.mass_matrix",
    "km.mass_matrix_full",
    "km.forcing",
    "km.forcing_full",
    "km.auxiliary_eqs",
    "km.to_linearizer()",
    "km.rhs()",
    "km.kanes_equations(bodies,loads)",
    "km._form_eoms()",
    "formed.mass_matrix",
    "formed.mass_matrix_full",
    "formed.forcing",
    "formed.forcing_full",
    "formed.mass_matrix_kin",
    "formed.forcing_kin",
    "formed.auxiliary_eqs",
    "formed.rhs()",
    'formed.rhs("LU")',
    'formed.rhs("GE")',
    'formed.rhs("CRAMER")',
    "formed.linearize()",
    "formed.linearize(A_and_B=True)",
    "formed.linearize(A_and_B=True,op_point={q1:0,q2:0,u1:0,u2:0})",
    "formed.linearize(op_point=[{q1:0},{q2:0,u1:0,u2:0}],simplify=True)",
    'formed.linearize(new_method=True,linear_solver="CRAMER")',
    "formed.bodylist",
    "formed.forcelist",
    "formed.bodies",
    "formed.loads",
    "km._form_fr([])",
    "km._form_fr(3)",
    "km._form_fr(None)",
    "km._form_frstar(None)",
    "km._form_frstar([q1])",
    "km.kanes_equations(bodies,[])",
]


def namespace(M, model, code):
    mech = importlib.import_module(M.__name__ + ".physics.mechanics")
    q1, q2, u1, u2, ua, f = mech.dynamicsymbols("q1 q2 u1 u2 ua f")
    t = mech.dynamicsymbols._t
    m, k, c, I = M.symbols("m k c I", positive=True)
    N = mech.ReferenceFrame("N")
    P = mech.Point("P")
    P.set_vel(
        N,
        q1.diff(t) * N.x + q2.diff(t) * N.y + (ua * N.z if model == "auxiliary" else 0),
    )
    loads = [
        (
            P,
            (-k * q1 + f) * N.x
            + c * u1 * N.y
            + (f * N.z if model == "auxiliary" else 0),
        )
    ]
    bodies = [mech.Particle("particle", P, m)]
    if model == "rigid":
        A = N.orientnew("A", "Axis", [q1, N.z])
        bodies = [
            mech.RigidBody("body", P, A, m, (mech.inertia(A, I, 2 * I, 3 * I), P))
        ]
    if model == "variable_mass":
        bodies = [mech.Particle("particle", P, m * (1 + t))]
    options = {"kd_eqs": [2 * q1.diff(t) - u1, 3 * q2.diff(t) - u2]}
    if model == "implicit":
        options["explicit_kinematics"] = False
    if model == "constrained":
        options |= {
            "q_dependent": [q2],
            "configuration_constraints": [q2 - q1**2],
            "u_dependent": [u2],
            "velocity_constraints": [q2.diff(t) - 2 * q1 * q1.diff(t)],
        }
    if model == "auxiliary":
        options["u_auxiliary"] = [ua]

    def make():
        return mech.KanesMethod(
            N,
            [q1] if model == "constrained" else [q1, q2],
            [u1] if model == "constrained" else [u1, u2],
            bodies=bodies,
            forcelist=loads,
            **options,
        )

    # Every case uses just one receiver. Keep its construction fresh, but
    # don't build an unused receiver or form equations on it.
    receiver = make()
    if code.startswith("formed."):
        receiver.kanes_equations()
        name = "formed"
    else:
        name = "km"
    return vars(mech) | locals() | {name: receiver}


def norm(v, M):
    if isinstance(v, dict):
        return {str(k): norm(x, M) for k, x in v.items()}
    if isinstance(v, (tuple, list)):
        return type(v).__name__, [norm(x, M) for x in v]
    if isinstance(v, (bool, str, int)) or v is None:
        return type(v).__name__, v
    return M.srepr(v), str(v)


@pytest.mark.parametrize(
    "model",
    ["particle", "rigid", "implicit", "constrained", "auxiliary", "variable_mass"],
)
@pytest.mark.parametrize("code", CODES)
def test_kane_oracle(model, code, stored_sympy_reference):
    def run(M):
        try:
            value = eval(code, namespace(M, model, code))
        except (
            ValueError,
            TypeError,
            AttributeError,
            NotImplementedError,
            IndexError,
        ) as error:
            return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
        return norm(value, M)

    actual = run(sympy_bela)
    if model == "constrained" and code in {'formed.rhs("GE")', 'formed.rhs("LU")'}:
        expected = ast.literal_eval(
            stored_sympy_reference(
                "KanesMethod constrained model RHS: normalized values and printed forms",
                {"model": model, "source": code},
                lambda: repr(run(sympy)),
            )
        )
    else:
        expected = run(sympy)
    assert actual == expected


@pytest.mark.parametrize(
    "code",
    [
        "KanesMethod(None,[q1],[u1])",
        "KanesMethod(N,q1,[u1])",
        "KanesMethod(N,[q1],u1)",
        "KanesMethod(N,[q1,q1],[u1])",
        "KanesMethod(N,[q1],[q1])",
        "KanesMethod(N,[q1],[u1],kd_eqs=[q1.diff(t)**2-u1])",
        "KanesMethod(N,[q1],[u1],kd_eqs=[q1.diff(t)-u1**2])",
        "KanesMethod(N,[q1],[u1],kd_eqs=[q1.diff(t),u1])",
        "KanesMethod(N,[q1],[u1],q_dependent=[q2])",
        "KanesMethod(N,[q1],[u1],configuration_constraints=[q1])",
        "KanesMethod(N,[q1],[u1],u_dependent=[u2])",
        "KanesMethod(N,[q1],[u1],velocity_constraints=[u1])",
        "KanesMethod(N,[q1],[u1],acceleration_constraints=[u1.diff(t)])",
        "KanesMethod(N,[],[u1])",
        "KanesMethod(N,[q1],[u1]).kindiffdict()",
        "KanesMethod(N,[q1],[u1]).kanes_equations([],[])",
    ],
)
def test_kane_constructor_errors(code):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        q1, q2, u1, u2 = mech.dynamicsymbols("q1 q2 u1 u2")
        t = mech.dynamicsymbols._t
        N = mech.ReferenceFrame("N")
        try:
            result = eval(code, vars(mech) | locals())
        except (TypeError, ValueError, AttributeError, NotImplementedError) as error:
            return type(error).__name__, str(error)
        return norm(result, M)

    assert run(sympy_bela) == run(sympy)


def kanes_method(root):
    return importlib.import_module(root + ".physics.mechanics.kane").KanesMethod


def outcome(fn):
    try:
        return "ok", fn()
    except (TypeError, AttributeError, ValueError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


def test_kindiffdict_signature():
    import inspect

    actual, expected = (
        kanes_method("sympy_bela").kindiffdict,
        kanes_method("sympy").kindiffdict,
    )
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))


@pytest.mark.parametrize(
    "args,kwargs",
    [([], {}), ([None], {}), ([42], {}), ([None, 1], {}), ([None], {"unexpected": 1})],
)
def test_kindiffdict_unbound_errors(args, kwargs):
    assert outcome(
        lambda: kanes_method("sympy_bela").kindiffdict(*args, **kwargs)
    ) == outcome(lambda: kanes_method("sympy").kindiffdict(*args, **kwargs))
