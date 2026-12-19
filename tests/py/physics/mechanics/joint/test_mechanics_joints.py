"""Live-oracle joint kinematics, attachment validation and adapter state."""

import importlib
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "kind",
    [
        "PinJoint",
        "PrismaticJoint",
        "CylindricalJoint",
        "PlanarJoint",
        "SphericalJoint",
        "WeldJoint",
    ],
)
@pytest.mark.parametrize(
    "model",
    [
        "rigid_default",
        "rigid_offset",
        "rigid_aligned",
        "particle_frames",
        "particle_default",
    ],
)
def test_joint_snapshot(kind, model):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        m, l = M.symbols("m l", positive=True)
        options = {}
        if model.startswith("rigid"):
            A = mech.RigidBody("A", mass=m)
            B = mech.RigidBody("B", mass=2 * m)
            if model == "rigid_offset":
                options |= {"parent_point": l * A.frame.x, "child_point": l * B.frame.y}
            if model == "rigid_aligned":
                options |= {
                    "parent_interframe": A.frame.y + A.frame.z,
                    "child_interframe": B.frame.x + B.frame.y,
                }
        else:
            A = mech.Particle("A", mass=m)
            B = mech.Particle("B", mass=2 * m)
            if model == "particle_frames":
                options |= {
                    "parent_interframe": mech.ReferenceFrame("N"),
                    "child_interframe": mech.ReferenceFrame("C"),
                }
        j = getattr(mech, kind)("J", A, B, **options)
        N = j._parent_frame
        C = j._child_frame
        values = [
            j.coordinates,
            j.speeds,
            j.kdes,
            C.dcm(N),
            C.ang_vel_in(N).to_matrix(N),
            B.masscenter.pos_from(A.masscenter).to_matrix(N),
            B.masscenter.vel(N).to_matrix(N),
            j.parent_point.pos_from(A.masscenter).to_matrix(N),
            j.child_point.pos_from(B.masscenter).to_matrix(C),
        ]
        extra = {}
        for name in [
            "joint_axis",
            "rotation_coordinate",
            "translation_coordinate",
            "rotation_speed",
            "translation_speed",
            "planar_coordinates",
            "planar_speeds",
            "rotation_axis",
            "planar_vectors",
        ]:
            if not hasattr(j, name):
                continue
            v = getattr(j, name)
            if name == "planar_vectors":
                v = [a.to_matrix(N) for a in v]
            elif name in ["joint_axis", "rotation_axis"]:
                v = v.to_matrix(N)
            extra[name] = M.srepr(v), str(v)
        return (
            [(M.srepr(v), str(v)) for v in values],
            extra,
            (
                str(j),
                repr(j),
                j.name,
                str(j.parent),
                str(j.child),
                j.parent_point.name,
                j.child_point.name,
                j.parent_interframe.name,
                j.child_interframe.name,
            ),
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "code",
    [
        "PinJoint(3,A,B)",
        'PinJoint("J",3,B)',
        'PinJoint("J",A,3)',
        'PinJoint("J",A,B,coordinates=x)',
        'PinJoint("J",A,B,speeds=x)',
        'PinJoint("J",A,B,coordinates=[q1,q2])',
        'PinJoint("J",A,B,coordinates=q1,speeds=q1)',
        'PinJoint("J",A,B,joint_axis=3)',
        'PinJoint("J",A,B,joint_axis=q1*N.x)',
        'PinJoint("J",A,B,joint_axis=other.x)',
        'PinJoint("J",A,B,parent_point=3)',
        'PinJoint("J",A,B,parent_point=q1*N.x)',
        'PinJoint("J",A,B,parent_interframe=3)',
        'PinJoint("J",A,B,parent_interframe=rot)',
        'SphericalJoint("J",A,B,rot_type="Quaternion")',
        'SphericalJoint("J",A,B,coordinates=[q1])',
        'PlanarJoint("J",A,B,planar_coordinates=[q1])',
        "Joint._axis(None,N)",
        "Joint._axis(N.y,N)",
        "Joint._choose_rotation_axis(N,N.x+N.y+N.z)",
        "Joint._choose_rotation_axis(N,N.x+N.z)",
        "Joint._choose_rotation_axis(N,N.x+N.y)",
        "Joint._choose_rotation_axis(N,N.z)",
        "Joint._create_aligned_interframe(N,N.x).dcm(N)",
        "Joint._create_aligned_interframe(N,-N.x).dcm(N)",
        "Joint._create_aligned_interframe(N,N.y+N.z).dcm(N)",
        'PinJoint("J",A,B,parent_axis=N.y,child_axis=B.frame.z).coordinates',
        'PinJoint("J",A,B,parent_joint_pos=N.y,child_joint_pos=B.frame.z).kdes',
        'PinJoint("J",A,B)._fill_coordinate_list([q1,None],2,offset=3)',
        'PinJoint("J",A,B)._fill_coordinate_list(None,1,number_single=1)',
        'PinJoint("J",A,B)._fill_coordinate_list(None,2,label="s",offset=-1)',
        'PinJoint("J",A,B)._fill_coordinate_list(None,1,label=3)',
        'SphericalJoint("J",A,B,coordinates=[q1,None,q2]).kdes',
    ],
)
def test_joint_helpers_oracle(code):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        Joint = importlib.import_module(M.__name__ + ".physics.mechanics.joint").Joint
        A = mech.RigidBody("A")
        B = mech.RigidBody("B")
        N = A.frame
        other = mech.ReferenceFrame("other")
        q1, q2 = mech.dynamicsymbols("q1 q2")
        x = M.Symbol("x")
        rot = N.orientnew("rot", "Axis", [q1, N.z])
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            try:
                out = eval(code, vars(mech) | locals())
            except (
                ValueError,
                TypeError,
                AttributeError,
                NotImplementedError,
            ) as error:
                return type(error).__name__, str(error)
        if isinstance(out, mech.Vector):
            out = out.to_matrix(N)
        return M.srepr(out), str(out)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("method", ["KanesMethod", "LagrangesMethod"])
@pytest.mark.parametrize("legacy", [False, True])
def test_joints_method_oracle(method, legacy):
    def run(M):
        mech = importlib.import_module(M.__name__ + ".physics.mechanics")
        m, k = M.symbols("m k", positive=True)
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            if legacy:
                A = mech.Body("A")
                B = mech.Body("B", mass=m)
            else:
                A = mech.RigidBody("A")
                B = mech.RigidBody("B", mass=m)
            j = mech.PrismaticJoint(
                "J",
                A,
                B,
                **(
                    {"speeds": mech.dynamicsymbols("q_J", 1)}
                    if method == "LagrangesMethod"
                    else {}
                ),
            )
            B.potential_energy = k * j.coordinates[0] ** 2 / 2
            jm = mech.JointsMethod(A, j)
            out = jm.form_eoms(getattr(mech, method))
            values = [
                jm.q,
                jm.u,
                jm.kdes,
                out,
                jm.mass_matrix,
                jm.forcing,
                jm.mass_matrix_full,
                jm.forcing_full,
                jm.rhs(),
            ]
            return (
                [(M.srepr(v), str(v)) for v in values],
                [str(b) for b in jm.bodies],
                len(jm.loads),
                type(jm.method).__name__,
            )

    assert run(sympy_bela) == run(sympy)
