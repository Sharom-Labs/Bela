"""The real Source evaluation hook deliberately declines all evaluation."""

from _native_case_types import C, E, M, T

CLASS = C("physics.quantum.state.Wavefunction")
CASES = [
    ("Wavefunction.eval", [CLASS, *args], {})
    for args in (
        (),
        (E("x**2"), E("x")),
        (E("sin(x)"), (E("x"), 0, 1)),
        (None, T("not sympified"), M("((1,I),)")),
    )
]
CASES += [("Wavefunction.eval", [CLASS], {"unexpected": True})]
