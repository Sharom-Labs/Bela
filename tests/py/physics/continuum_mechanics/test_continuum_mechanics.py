"""Continuum mechanics (beams, trusses, cables, arches) against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def beam_hinges(m):
    from importlib import import_module

    Beam = import_module(m.__name__ + ".physics.continuum_mechanics.beam").Beam
    E, I = m.symbols("E I")
    b = Beam(20, E, I)
    r0, m0 = b.apply_support(0, type="fixed")
    w8 = b.apply_sliding_hinge(8)
    r13 = b.apply_support(13, type="pin")
    p16 = b.apply_rotation_hinge(16)
    r20 = b.apply_support(20, type="roller")
    b.apply_load(-10, 5, -1)
    b.apply_load(-2, 14, 0, end=20)
    b.solve_for_reaction_loads(r0, m0, r13, r20)
    return [
        m.srepr(b.load),
        sorted((str(k), m.srepr(v)) for k, v in b.reaction_loads.items()),
        sorted((str(k), m.srepr(v)) for k, v in b.deflection_jumps.items()),
        sorted((str(k), m.srepr(v)) for k, v in b.rotation_jumps.items()),
        m.srepr(b.bending_moment()),
        str(b),
        str(w8),
        str(p16),
    ]


def beam_maxima(m):
    from importlib import import_module

    Beam = import_module(m.__name__ + ".physics.continuum_mechanics.beam").Beam
    b = Beam(10, 1, 1)
    r1, r2 = b.apply_support(0, "pin"), b.apply_support(10, "roller")
    b.apply_load(-4, 0, 0, end=6)
    b.apply_load(-3, 8, -1)
    b.solve_for_reaction_loads(r1, r2)
    return [
        m.srepr(b.max_shear_force()),
        m.srepr(b.max_bmoment()),
        m.srepr(b.slope()),
        m.srepr(b.deflection()),
    ]


def beam_ild(m):
    from importlib import import_module

    Beam = import_module(m.__name__ + ".physics.continuum_mechanics.beam").Beam
    F = m.Symbol("F")
    b = Beam(12, 1, 1)
    r0, r12 = b.apply_support(0, "pin"), b.apply_support(12, "roller")
    b.solve_for_ild_reactions(F, r0, r12)
    b.solve_for_ild_shear(4, F, r0, r12)
    b.solve_for_ild_moment(4, F, r0, r12)
    return [
        sorted((str(k), m.srepr(v)) for k, v in b.ild_reactions.items()),
        m.srepr(b.ild_shear),
        m.srepr(b.ild_moment),
    ]


def beam3d(m):
    from importlib import import_module

    Beam3D = import_module(m.__name__ + ".physics.continuum_mechanics.beam").Beam3D
    l, E, G, I, A = m.symbols("l E G I A")
    b = Beam3D(l, E, G, I, A)
    b.apply_load(5, 0, 0, dir="y")
    b.apply_moment_load(4, 0, 0, dir="z")
    b.bc_slope = [(0, [0, 0, 0]), (l, [0, 0, 0])]
    b.bc_deflection = [(0, [0, 0, 0]), (l, [0, 0, 0])]
    b.solve_slope_deflection()
    return [m.srepr(v) for v in b.shear_force() + b.bending_moment() + b.deflection()]


def truss(m):
    from importlib import import_module

    Truss = import_module(m.__name__ + ".physics.continuum_mechanics.truss").Truss
    P = m.Symbol("P")
    t = Truss()
    t.add_node(("A", 0, 0), ("B", 3, 4), ("C", 6, 0))
    t.add_member(("AB", "A", "B"), ("BC", "B", "C"), ("AC", "A", "C"))
    t.apply_load(("B", P, 270))
    t.apply_support(("A", "pinned"), ("C", "roller"))
    t.solve()
    return [
        sorted((k, m.srepr(v)) for k, v in t.reaction_loads.items()),
        sorted((k, m.srepr(v)) for k, v in t.internal_forces.items()),
    ]


def cable(m):
    from importlib import import_module

    Cable = import_module(m.__name__ + ".physics.continuum_mechanics.cable").Cable
    c = Cable(("A", 0, 10), ("B", 10, 10))
    c.apply_load(-1, ("X", 3, 5, 6, 270))
    c.apply_load(-1, ("Y", 7, 4, 2, 270))
    c.solve()
    return [
        sorted((str(k), m.srepr(v)) for k, v in c.tension.items()),
        sorted((str(k), m.srepr(v)) for k, v in c.reaction_loads.items()),
        m.srepr(c.length),
    ]


def arch(m):
    from importlib import import_module

    Arch = import_module(m.__name__ + ".physics.continuum_mechanics.arch").Arch
    t = m.Symbol("t")
    a = Arch((0, 0), (16, 0), crown_x=8, crown_y=5)
    a.apply_load(0, "C", start=3, end=5, mag=t)
    a.apply_load(-1, "D", start=10, mag=2 * t, angle=270)
    a.solve()
    return [
        sorted((str(k), m.srepr(v)) for k, v in a.reaction_force.items()),
        m.srepr(a.bending_moment_at(4)),
        m.srepr(a.get_shape_eqn),
    ]


def singularity_integrals(m):
    x, P = m.symbols("x P")
    return [
        m.srepr(m.integrate(P * m.SingularityFunction(x, 2, n), x))
        for n in (-4, -3, -2, -1)
    ]


def beam3d_torsion_without_moments(m):
    from importlib import import_module

    Beam3D = import_module(m.__name__ + ".physics.continuum_mechanics.beam").Beam3D
    E, G, I, A = m.symbols("E G I A")
    b = Beam3D(10, E, G, I, A)
    b.apply_load(4, 0, 0, dir="y")
    b.solve_for_torsion()
    return m.srepr(b.angular_deflection())


CASES = [
    beam_hinges,
    beam3d_torsion_without_moments,
    beam_maxima,
    beam_ild,
    beam3d,
    truss,
    cable,
    arch,
    singularity_integrals,
]


def outcome(case, m):
    try:
        return ["ok", case(m)]
    except Exception as error:  # noqa: BLE001 - compare the error
        return ["err", type(error).__name__, str(error)]


@pytest.mark.parametrize("case", CASES, ids=[c.__name__ for c in CASES])
def test_matches_sympy(case, sympy_reference):
    expected = sympy_reference.expected_value(
        ("continuum_mechanics", case.__name__), lambda: outcome(case, sympy)
    )
    assert outcome(case, sympy_bela) == expected
