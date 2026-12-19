"""Beam plots (the plot objects' series and grids) against SymPy's."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def planar_beam(module, beam):
    R1, R2 = module.symbols("R1 R2")
    b = beam.Beam(8, 200 * (10**9), 400 * (10**-6))
    b.apply_load(5000, 2, -1)
    b.apply_load(R1, 0, -1)
    b.apply_load(R2, 8, -1)
    b.apply_load(10000, 4, 0, end=8)
    b.bc_deflection = [(0, 0), (8, 0)]
    b.solve_for_reaction_loads(R1, R2)
    return {"b": b}


def influence_beam(module, beam):
    E, I, R0, R7 = module.symbols("E I R_0 R_7")
    s = beam.Beam(10, E, I)
    s.apply_support(0, "roller")
    s.apply_support(7, "roller")
    s.apply_load(5, 4, -1)
    return {"s": s, "R0": R0, "R7": R7}


def spatial_beam(module, beam):
    b3 = beam.Beam3D(20, 40, 21, 100, 25)
    x = b3.variable
    b3.apply_load(15, start=0, order=0, dir="z")
    b3.apply_load(12 * x, start=0, order=0, dir="y")
    b3.bc_deflection = [(0, [0, 0, 0]), (20, [0, 0, 0])]
    R1b, R2b, R3b, R4b = module.symbols("R1:5")
    b3.apply_load(R1b, start=0, order=-1, dir="z")
    b3.apply_load(R2b, start=20, order=-1, dir="z")
    b3.apply_load(R3b, start=0, order=-1, dir="y")
    b3.apply_load(R4b, start=20, order=-1, dir="y")
    b3.solve_for_reaction_loads(R1b, R2b, R3b, R4b)
    return {"b3": b3}


def run(module, code):
    importlib.import_module(module.__name__ + ".plotting.plot").unset_show()
    beam = importlib.import_module(
        module.__name__ + ".physics.continuum_mechanics.beam"
    )
    receiver = code.lstrip("(").split(".", 1)[0]
    builder = {"b": planar_beam, "s": influence_beam, "b3": spatial_beam}[receiver]
    ns = builder(module, beam)
    try:
        return str(eval(code, ns))
    except Exception as e:  # noqa: BLE001 - exception parity with SymPy
        return f"ERR {type(e).__name__}: {e}"


CASES = [
    "b.plot_shear_force()",
    "b.plot_bending_moment()",
    "b.plot_slope()",
    "b.plot_deflection()",
    "b.plot_shear_stress()",
    "b.plot_loading_results()",
    "s.plot_ild_shear()",
    "s.plot_ild_reactions()",
    "(s.solve_for_ild_reactions(1, R0, R7), s.plot_ild_reactions())[1]",
    "(s.solve_for_ild_shear(4, 1, R0, R7), s.plot_ild_shear())[1]",
    "(s.solve_for_ild_moment(4, 1, R0, R7), s.plot_ild_moment())[1]",
    "b3.plot_shear_force()",
    "b3.plot_bending_moment('y')",
    "b3.plot_slope()",
    "b3.plot_deflection('Z')",
    "b3.plot_shear_stress()",
    "b3.plot_loading_results('y')",
    "b3.plot_shear_force('w')",
]


@pytest.mark.parametrize("code", CASES)
def test_beam_plots(code, stored_sympy_reference):
    actual = run(sympy_bela, code)
    expected = stored_sympy_reference(
        "beam plot series and grid text or exception, without showing figure",
        {"code": code},
        lambda: run(sympy, code),
    )
    assert actual == expected


def tension(module, kind):
    importlib.import_module(module.__name__ + ".plotting.plot").unset_show()
    cable = importlib.import_module(
        module.__name__ + ".physics.continuum_mechanics.cable"
    )
    if kind == "point":
        c = cable.Cable(("A", 0, 10), ("B", 10, 10))
        c.apply_load(-1, ("P", 2, 7.26, 3, 270))
        c.apply_load(-1, ("Z", 8, 7.63, 5, 270))
        c.solve()
    else:
        c = cable.Cable(("A", 0, 40), ("B", 100, 20))
        c.apply_load(0, ("X", 850))
        c.solve(58.58)
    return str(c.plot_tension())


@pytest.mark.parametrize("kind", ["point", "distributed"])
def test_cable_plot_tension(kind, sympy_reference):
    expected = sympy_reference.expected_value(
        ("cable_plot_tension", kind), lambda: tension(sympy, kind)
    )
    assert tension(sympy_bela, kind) == expected
