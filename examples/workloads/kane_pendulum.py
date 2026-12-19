"""Equations of motion of an n-link pendulum by Kane's method, then code
generation, as in robotics and multibody dynamics (``sympy.physics.mechanics``,
PyDy, SymForce).

Robot arms, vehicles and mechanisms are modelled as chains of rigid bodies;
Kane's method derives the mass matrix and forcing vector symbolically, and
common-subexpression elimination prepares them for generated C or C++ code.
Expressions grow quickly with the number of links, which is where SymPy gets
slow on real models.

This is the classic PyDy n-pendulum: ``--size`` point masses on massless rods
in a plane, under gravity.

    python examples/workloads/kane_pendulum.py --backend sympy --size 4
"""

from _common import Timer, module, parse, report


def main():
    args = parse(__doc__.splitlines()[0], "number of links", 4)
    sp = module(args.backend)
    me = module(args.backend, "physics.mechanics")
    n = int(args.size)
    t = Timer()

    with t("model"):
        q = me.dynamicsymbols(f"q:{n}")
        u = me.dynamicsymbols(f"u:{n}")
        m = sp.symbols(f"m:{n}")
        length = sp.symbols(f"l:{n}")
        g, time = sp.symbols("g t")
        frame = me.ReferenceFrame("N")
        origin = me.Point("O")
        origin.set_vel(frame, 0)
        particles, loads, kdes = [], [], []
        previous = origin
        for i in range(n):
            link = frame.orientnew(f"A{i}", "Axis", [q[i], frame.z])
            link.set_ang_vel(frame, u[i] * frame.z)
            point = previous.locatenew(f"P{i}", length[i] * link.x)
            point.v2pt_theory(previous, frame, link)
            particles.append(me.Particle(f"Pa{i}", point, m[i]))
            loads.append((point, m[i] * g * frame.x))
            kdes.append(q[i].diff(time) - u[i])
            previous = point

    with t("Kane's method"):
        kane = me.KanesMethod(frame, q_ind=q, u_ind=u, kd_eqs=kdes)
        fr, frstar = kane.kanes_equations(particles, loads)
        mass = kane.mass_matrix_full
        forcing = kane.forcing_full

    with t("cse for codegen"):
        replacements, reduced = sp.cse([mass, forcing])

    with t("linearize"):
        linearizer = kane.to_linearizer()
        a_matrix, b_matrix = linearizer.linearize(A_and_B=True)

    report(
        args,
        t,
        [fr, frstar, mass, forcing, replacements, reduced, a_matrix, b_matrix],
        links=n,
        cse_terms=len(replacements),
    )


if __name__ == "__main__":
    main()
