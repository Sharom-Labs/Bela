"""Live oracle checks for actuator constitutive laws and immutable state."""

import importlib
import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CODES = [
    "ForceActuator(f,path)",
    "ForceActuator(f,path).force",
    "ForceActuator(f,path).to_loads()",
    "ForceActuator(None,path)",
    'ForceActuator("f",path)',
    "ForceActuator(f,0)",
    "LinearSpring(k,path)",
    "LinearSpring(k,path,l)",
    "LinearSpring(k,path).force",
    "LinearSpring(k,path,l).force",
    "LinearSpring(k,path,l).to_loads()",
    "LinearSpring(None,path)",
    "LinearSpring(k,0)",
    "LinearSpring(k,path,None)",
    "LinearDamper(c,path)",
    "LinearDamper(c,path).force",
    "LinearDamper(c,path).to_loads()",
    'LinearDamper("c",path)',
    "TorqueActuator(f,2*N.z,N)",
    "TorqueActuator(f,N.z,body,reaction)",
    "TorqueActuator(f,2*N.z,N).to_loads()",
    "TorqueActuator(f,N.z,body,reaction).to_loads()",
    "TorqueActuator(None,N.z,N)",
    "TorqueActuator(f,0,N)",
    "TorqueActuator(f,N.z,0)",
    "TorqueActuator(f,N.z,N,0)",
    "DuffingSpring(k,beta,path)",
    "DuffingSpring(k,beta,path,l)",
    "DuffingSpring(k,beta,path,l).force",
    "DuffingSpring(k,beta,path,l).to_loads()",
    'DuffingSpring("k",beta,path)',
    "DuffingSpring(k,beta,0)",
    "DuffingSpring(None,beta,path)",
    "DuffingSpring(k,None,path)",
    "DuffingSpring(k,beta,path,None)",
    "CoulombKineticFriction(mu,fn,path)",
    "CoulombKineticFriction(mu,fn,path).force",
    "CoulombKineticFriction(mu,fn,path).to_loads()",
    "CoulombKineticFriction(mu,fn,path,mu_s=mus,v_s=vs,sigma=c)",
    "CoulombKineticFriction(mu,fn,path,mu_s=mus,v_s=vs,sigma=c).force",
    "CoulombKineticFriction(mu,fn,path,mu_s=mus,v_s=vs,sigma=c).to_loads()",
    "CoulombKineticFriction(None,fn,path).force",
    "CoulombKineticFriction(mu,fn,path,v_s=0).force",
    "CoulombKineticFriction(mu,None,path)",
    "CoulombKineticFriction(mu,fn,0)",
    'CoulombKineticFriction("mu",fn,path)',
    "(friction.mu_k,friction.mu_s,friction.f_n,friction.sigma,friction.v_s)",
]


def namespace(M):
    mech = importlib.import_module(M.__name__ + ".physics.mechanics")
    N = mech.ReferenceFrame("N")
    O = mech.Point("O")
    q = mech.dynamicsymbols("q")
    P = O.locatenew("P", q * N.x + N.y)
    path = mech.LinearPathway(O, P)
    f, k, l, c, beta, mu, mus, fn, vs = M.symbols("f k l c beta mu mus fn vs")
    body = mech.RigidBody("body", frame=N)
    reaction = mech.RigidBody("reaction")
    friction = mech.CoulombKineticFriction(mu, fn, path)
    return vars(mech) | locals()


def norm(v, M):
    if isinstance(v, (list, tuple)):
        return type(v).__name__, [norm(x, M) for x in v]
    if isinstance(v, (int, str, bool)) or v is None:
        return type(v).__name__, v
    return M.srepr(v), str(v)


def error_value(error):
    return type(error).__name__, re.sub(
        r"0x[0-9a-f]+", "0xADDR", str(error).replace("sympy_bela.", "sympy.")
    )


@pytest.mark.parametrize("code", CODES)
def test_actuator_oracle(code):
    def run(M):
        try:
            return norm(eval(code, namespace(M)), M)
        except (TypeError, ValueError, AttributeError) as error:
            return error_value(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "code,attribute,value",
    [
        ("ForceActuator(f,path)", "force", "2*f"),
        ("ForceActuator(f,path)", "pathway", "path"),
        ("LinearSpring(k,path)", "force", "f"),
        ("LinearSpring(k,path)", "stiffness", "2*k"),
        ("LinearSpring(k,path)", "equilibrium_length", "l"),
        ("LinearDamper(c,path)", "force", "f"),
        ("LinearDamper(c,path)", "damping", "2*c"),
        ("TorqueActuator(f,N.z,N)", "axis", "N.x"),
        ("TorqueActuator(f,N.z,N)", "torque", "f"),
        ("TorqueActuator(f,N.z,N)", "target_frame", "reaction"),
        ("TorqueActuator(f,N.z,N)", "reaction_frame", "None"),
        ("DuffingSpring(k,beta,path)", "force", "f"),
        ("DuffingSpring(k,beta,path)", "linear_stiffness", "k"),
        ("DuffingSpring(k,beta,path)", "nonlinear_stiffness", "beta"),
        ("DuffingSpring(k,beta,path)", "equilibrium_length", "l"),
        ("CoulombKineticFriction(mu,fn,path)", "force", "f"),
        ("CoulombKineticFriction(mu,fn,path)", "mu_k", "mu"),
    ],
)
def test_actuator_setters(code, attribute, value):
    def run(M):
        ns = namespace(M)
        obj = eval(code, ns)
        try:
            setattr(obj, attribute, eval(value, ns))
        except (TypeError, ValueError, AttributeError) as error:
            return error_value(error)
        return norm((obj, obj.force), M)

    assert run(sympy_bela) == run(sympy)


def test_non_expression_in_sympy_namespace():
    class Fixture:
        pass

    Fixture.__module__ = "sympy.custom_fixture"

    def run(M):
        with pytest.raises(M.SympifyError) as error:
            M.sympify(Fixture(), strict=True)
        return error_value(error.value)

    assert run(sympy_bela) == run(sympy)


def test_force_actuator_to_loads_signature():
    import inspect

    actual = importlib.import_module("sympy_bela.sympy.physics.mechanics").ForceActuator.to_loads
    expected = importlib.import_module("sympy.physics.mechanics").ForceActuator.to_loads
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), ([None], {}), ([42], {}), ([None], {"unexpected": 1})]
)
def test_force_actuator_to_loads_binding_errors(args, kwargs):
    def run(root):
        method = importlib.import_module(root + ".physics.mechanics").ForceActuator
        try:
            return "ok", method.to_loads(*args, **kwargs)
        except (TypeError, AttributeError, ValueError) as exc:
            return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")

    assert run("sympy_bela") == run("sympy")
