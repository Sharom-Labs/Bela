"""Mechanics bodies and inertia compared with the live SymPy oracle."""

import copy
import importlib
import inspect
import pickle
import warnings
from types import SimpleNamespace

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CODES = [
    'Particle("p")',
    'RigidBody("b")',
    "repr(p)",
    "repr(b)",
    "str(p)",
    "(p.name,p.point is p.masscenter,p.mass,p.potential_energy,p.points)",
    "(b.x,b.y,b.z,b.central_inertia)",
    "inertia(N,1,2,3,4,5,6)",
    'inertia(N,"m",2,3)',
    "Inertia(inertia(N,1,2,3),O)",
    "Inertia(O,inertia(N,1,2,3))",
    "Inertia.from_inertia_scalars(O,N,1,2,3,4,5,6)",
    "inertia_of_point_mass(m,P.pos_from(O),N)",
    "p.linear_momentum(N)",
    "p.angular_momentum(O,N)",
    "p.kinetic_energy(N)",
    "p.parallel_axis(O,N)",
    "b.linear_momentum(N)",
    "b.angular_momentum(O,N)",
    "b.kinetic_energy(N)",
    "b.parallel_axis(O)",
    "b.parallel_axis(O,N)",
    "linear_momentum(N,p,b)",
    "angular_momentum(O,N,p,b)",
    "kinetic_energy(N,p,b)",
    "potential_energy(p,b)",
    "Lagrangian(N,p,b)",
    "linear_momentum(N)",
    "angular_momentum(O,N)",
    "kinetic_energy(N)",
    "potential_energy()",
    "Lagrangian(N)",
    "functions.center_of_mass(O,p,b)",
    "functions.center_of_mass(O)",
    "linear_momentum(0,p)",
    "angular_momentum(0,0,p)",
    "angular_momentum(0,N,p)",
    "kinetic_energy(0,p)",
    "Lagrangian(0,p)",
    "linear_momentum(N,0)",
    "angular_momentum(O,N,0)",
    "kinetic_energy(N,0)",
    "potential_energy(0)",
    "Lagrangian(N,0)",
    "Particle(3)",
    "RigidBody(3)",
    'Particle("p",0)',
    'RigidBody("b",frame=0)',
    'RigidBody("b",P,N,m,0)',
    'RigidBody("b",P,N,m,(1,O))',
    'RigidBody("b",P,N,m,(inertia(N,1,2,3),0))',
    "Inertia(0,O)",
    "Inertia(inertia(N,1,2,3),0)",
    "Inertia(inertia(N,1,2,3),O)+(1,2)",
    "(1,2)+Inertia(inertia(N,1,2,3),O)",
    "Inertia(inertia(N,1,2,3),O)*2",
    "2*Inertia(inertia(N,1,2,3),O)",
    "inertia(0,1,2,3)",
    "(p.set_potential_energy(3),p.potential_energy)",
    "(b.set_potential_energy(4),b.potential_energy)",
]


def namespace(M):
    mech = importlib.import_module(M.__name__ + ".physics.mechanics")
    functions = importlib.import_module(M.__name__ + ".physics.mechanics.functions")
    N = mech.ReferenceFrame("N")
    O = mech.Point("O")
    m = M.Symbol("m")
    q = mech.dynamicsymbols("q")
    P = O.locatenew("P", 2 * N.x + 3 * N.y)
    P.set_vel(N, q * N.y)
    A = N.orientnew("A", "Axis", [q, N.z])
    p = mech.Particle("p", P, m)
    b = mech.RigidBody("b", P, A, m, (mech.inertia(A, 1, 2, 3), P))
    p.potential_energy = 2 * q
    b.potential_energy = 3 * q
    return vars(mech) | locals()


def norm(value, M):
    if isinstance(value, (tuple, list)):
        return type(value).__name__, [norm(v, M) for v in value]
    if isinstance(value, (str, bool, int)) or value is None:
        return type(value).__name__, value
    return str(value), M.srepr(value)


def run(M, code):
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            result = norm(eval(code, namespace(M)), M)
        except (ValueError, TypeError, AttributeError) as error:
            result = type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    return result, [
        (w.category.__name__, str(w.message).replace("sympy_bela.", "sympy."))
        for w in caught
    ]


@pytest.mark.parametrize("code", CODES)
def test_body_oracle(code):
    assert run(sympy_bela, code) == run(sympy, code)


@pytest.mark.parametrize(
    "target,value",
    [
        ("p.mass", '"new_m"'),
        ("p.point", "O"),
        ("p.point", "0"),
        ("p.potential_energy", '"new_e"'),
        ("b.frame", "N"),
        ("b.frame", "0"),
        ("b.central_inertia", "inertia(N,4,5,6)"),
        ("b.central_inertia", "0"),
        ("b.inertia", "(inertia(N,4,5,6),O)"),
        ("b.mass", "2*m"),
        ("b.masscenter", "O"),
    ],
)
def test_body_mutation(target, value):
    def run(M):
        ns = namespace(M)
        try:
            obj, attr = target.split(".", 1)
            setattr(ns[obj], attr, eval(value, ns))
        except (TypeError, ValueError) as error:
            return type(error).__name__, str(error)
        p, b = ns["p"], ns["b"]
        return norm((p, p.mass, p.potential_energy, b, b.mass, b.central_inertia), M)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("method", ["kinetic_energy", "angular_momentum"])
def test_particle_invalid_velocity_callback(method):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")

        class BadPoint(mech.Point):
            def vel(self, frame):
                return 3

        N = mech.ReferenceFrame("N")
        P = BadPoint("P")
        p = mech.Particle("p", P, 2)
        try:
            value = (
                p.kinetic_energy(N)
                if method == "kinetic_energy"
                else p.angular_momentum(P, N)
            )
        except (TypeError, AttributeError) as error:
            return type(error).__name__, str(error)
        return norm(value, M)

    assert run(sympy_bela) == run(sympy)


OPS = [
    ("Body", "clear_loads"),
    ("Particle", "linear_momentum"),
    ("RigidBody", "linear_momentum"),
    ("RigidBody", "angular_momentum"),
    ("RigidBody", "__repr__"),
    ("Particle", "set_potential_energy"),
    ("RigidBody", "set_potential_energy"),
]


def mechanics(root):
    return importlib.import_module(root + ".physics.mechanics")


def outcome(fn):
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", DeprecationWarning)
            return "ok", fn()
    except (TypeError, AttributeError, ValueError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


@pytest.mark.parametrize("name,method", OPS)
def test_signature(name, method):
    fn = getattr(getattr(mechanics("sympy_bela"), name), method)
    expected = getattr(getattr(mechanics("sympy"), name), method)
    assert str(inspect.signature(fn)) == str(inspect.signature(expected))


@pytest.mark.parametrize("name,method", OPS)
@pytest.mark.parametrize(
    "args,kw",
    [
        ([], {}),
        ([None], {}),
        ([None, 1], {}),
        ([None, 1, 2], {}),
        ([None], {"unexpected": 1}),
    ],
)
def test_binding_errors(name, method, args, kw):
    assert outcome(
        lambda: getattr(getattr(mechanics("sympy_bela"), name), method)(*args, **kw)
    ) == outcome(
        lambda: getattr(getattr(mechanics("sympy"), name), method)(*args, **kw)
    )


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_momenta_after_copy_and_pickle(protocol):
    results = []
    for root in ("sympy", "sympy_bela"):
        m = mechanics(root)
        n, b = m.ReferenceFrame("N"), m.ReferenceFrame("B")
        b.orient_axis(n, n.z, 0)
        b.set_ang_vel(n, 3 * n.z)
        o, p = m.Point("O"), m.Point("P")
        p.set_pos(o, 2 * n.x)
        p.set_vel(n, 4 * n.y)
        particle = m.Particle("A", p, 5)
        body = m.RigidBody("R", p, b, 5, (m.inertia(b, 1, 2, 3), p))
        rows = []
        for obj in (particle, body):
            assert str(copy.copy(obj).linear_momentum(n)) == str(obj.linear_momentum(n))
            assert repr(copy.deepcopy(obj)) == repr(obj)
            if protocol < 2:
                with pytest.raises(
                    NotImplementedError, match="Only pickle protocol 2 or higher"
                ):
                    pickle.dumps(obj, protocol)
            else:
                restored = pickle.loads(pickle.dumps(obj, protocol))
                assert repr(restored) == repr(obj)
            rows.append(
                (
                    str(obj.linear_momentum(n)),
                    str(obj.angular_momentum(o, n)),
                    repr(obj),
                )
            )
        results.append(rows)
    assert results[0] == results[1]


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "module_name,owner", [("particle", "Particle"), ("rigidbody", "RigidBody")]
)
def test_potential_energy_warning_error_prevents_assignment(root, module_name, owner):
    mod = importlib.import_module(root + ".physics.mechanics." + module_name)
    obj = SimpleNamespace()
    with warnings.catch_warnings():
        warnings.simplefilter("error", DeprecationWarning)
        with pytest.raises(DeprecationWarning):
            getattr(mod, owner).set_potential_energy(obj, 2)
    assert not hasattr(obj, "potential_energy")
