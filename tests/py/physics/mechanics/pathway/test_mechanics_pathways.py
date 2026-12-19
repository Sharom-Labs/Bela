"""Oracle coverage for wrapping geometry, immutable pathways and legacy loads."""

import importlib
import re
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CODES = [
    'Body("default")',
    'Body("particle",mass=m)',
    'Body("rigid",mass=m,central_inertia=inertia(N,1,2,3))',
    "repr(bp)",
    "repr(br)",
    "(bp.is_rigidbody,br.is_rigidbody,bp.inertia,br.inertia)",
    "bp.kinetic_energy(N)",
    "br.kinetic_energy(N)",
    "br.kinetic_energy(bp)",
    "bp.parallel_axis(O,N)",
    "br.parallel_axis(O,N)",
    "bp.masscenter_vel(N)",
    "bp.masscenter_vel(br)",
    "bp.ang_vel_in(N)",
    "bp.dcm(N)",
    "bp.masscenter_vel(3)",
    "bp.ang_vel_in(3)",
    "bp.dcm(3)",
    "Body(3)",
    "bp.apply_force(3)",
    "bp.apply_force(N.x,point=3)",
    "bp.apply_torque(3)",
    "bp.remove_load(N)",
    "(bp.apply_force(N.x),bp.apply_force(2*N.x),bp.loads)",
    "(bp.apply_force(N.x,P),bp.apply_force(N.y,Q),bp.remove_load(P),bp.loads)",
    "(bp.apply_force(N.x,reaction_body=br,reaction_point=P),bp.loads,br.loads)",
    "(bp.apply_torque(N.z),bp.apply_torque(2*N.z),bp.loads)",
    "(bp.apply_torque(N.z,reaction_body=br),bp.loads,br.loads)",
    "(bp.apply_torque(N.z),bp.remove_load(),bp.loads)",
    "(bp.apply_force(N.x),bp.clear_loads(),bp.loads)",
    "LinearPathway(O,P)",
    "LinearPathway(O,P).length",
    "LinearPathway(O,P).extension_velocity",
    "LinearPathway(O,P).to_loads(f)",
    "LinearPathway(O,P).to_loads(-f)",
    "LinearPathway(O,P).to_loads(0)",
    "LinearPathway(O)",
    "LinearPathway(O,P,Q)",
    "LinearPathway(0,P)",
    "ObstacleSetPathway(O,P,Q)",
    "ObstacleSetPathway(O,P,Q).length",
    "ObstacleSetPathway(O,P,Q).extension_velocity",
    "ObstacleSetPathway(O,P,Q).to_loads(f)",
    "ObstacleSetPathway(O,P)",
    "WrappingSphere(r,O)",
    "sphere.point_on_surface(A)",
    "sphere.point_on_surface(P)",
    "sphere.geodesic_length(A,B)",
    "sphere.geodesic_length(B,A)",
    "sphere.geodesic_length(A,P)",
    "sphere.geodesic_end_vectors(A,B)",
    "sphere.geodesic_end_vectors(A,A)",
    "WrappingCylinder(r,O,2*N.z)",
    "cylinder.point_on_surface(A)",
    "cylinder.geodesic_length(A,B)",
    "cylinder.geodesic_length(B,A)",
    "cylinder.geodesic_length(A,C)",
    "cylinder.geodesic_end_vectors(A,B)",
    "cylinder.geodesic_end_vectors(B,A)",
    "cylinder.geodesic_end_vectors(A,C)",
    "cylinder.geodesic_end_vectors(A,A)",
    "cylinder.geodesic_length(A,P)",
    "WrappingPathway(A,B,sphere)",
    "WrappingPathway(A,B,sphere).length",
    "WrappingPathway(A,B,sphere).extension_velocity",
    "WrappingPathway(A,B,sphere).to_loads(f)",
    "WrappingPathway(A,B,cylinder).to_loads(f)",
    "WrappingPathway(A,B,0)",
    "wg._directional_atan(M.S.One,M.S.One)",
    "wg._directional_atan(-M.S.One,M.S.One)",
    "wg._directional_atan(M.S.Zero,-M.S.One)",
    "wg._directional_atan(M.sin(q),M.cos(q))",
    "wg._directional_atan(-M.sin(q),M.cos(q))",
    "wg._directional_atan(M.S.One,q)",
    "wg._directional_atan(q,M.S.One)",
    "wg._directional_atan(q,r)",
]


def namespace(M):
    mech = importlib.import_module(M.__name__ + ".physics.mechanics")
    wg = importlib.import_module(M.__name__ + ".physics.mechanics.wrapping_geometry")
    N = mech.ReferenceFrame("N")
    O = mech.Point("O")
    m, f = M.symbols("m f")
    r = M.Symbol("r", positive=True)
    q = mech.dynamicsymbols("q")
    P = O.locatenew("P", q * N.x + 2 * N.y)
    Q = O.locatenew("Q", 3 * N.x + q * N.z)
    P.set_vel(N, q * N.y)
    bp = mech.Body("bp", P, m, N)
    br = mech.Body("br", Q, m, N, mech.inertia(N, 1, 2, 3))
    P.set_vel(N, q * N.y)
    Q.set_vel(N, q * N.x)
    A = O.locatenew("A", r * N.x)
    B = O.locatenew("B", r * N.y)
    C = O.locatenew("C", r * N.x + q * N.z)
    sphere = mech.WrappingSphere(r, O)
    cylinder = mech.WrappingCylinder(r, O, N.z)
    return vars(mech) | locals()


def norm(value, M):
    if isinstance(value, (tuple, list)):
        return type(value).__name__, [norm(v, M) for v in value]
    if isinstance(value, (str, bool, int)) or value is None:
        return type(value).__name__, value
    return M.srepr(value), str(value)


@pytest.mark.parametrize("code", CODES)
def test_pathway_oracle(code):
    def run(M):
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            try:
                result = norm(eval(code, namespace(M)), M)
            except (
                TypeError,
                ValueError,
                AttributeError,
                NotImplementedError,
                NameError,
            ) as error:
                result = (
                    type(error).__name__,
                    re.sub(
                        r"(?<=<property object at )0x[0-9a-f]+",
                        "0xADDR",
                        str(error).replace("sympy_bela.", "sympy."),
                    ),
                )
        return result, [
            (w.category.__name__, str(w.message).replace("sympy_bela.", "sympy."))
            for w in caught
        ]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "obj,attribute,value",
    [
        ("LinearPathway(O,P)", "attachments", "(P,Q)"),
        ("ObstacleSetPathway(O,P,Q)", "attachments", "(O,P,Q)"),
        ("WrappingPathway(A,B,sphere)", "geometry", "cylinder"),
        ("sphere", "radius", "2*r"),
        ("sphere", "point", "P"),
        ("cylinder", "axis", "2*N.x"),
        ("cylinder", "axis", "0"),
    ],
)
def test_immutable_and_geometry_setters(obj, attribute, value):
    def run(M):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            ns = namespace(M)
            target = eval(obj, ns)
            try:
                setattr(target, attribute, eval(value, ns))
            except (AttributeError, TypeError, ValueError) as error:
                return type(error).__name__, re.sub(
                    r"(?<=<property object at )0x[0-9a-f]+",
                    "0xADDR",
                    str(error).replace("sympy_bela.", "sympy."),
                )
            return norm(target, M)

    assert run(sympy_bela) == run(sympy)
