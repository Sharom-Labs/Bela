"""Controlled-gate lazy predicate over complete quantum owners and data inputs."""

from _native_case_types import ST


def Q(name, *args):
    return ST("quantum." + name, *args)


GATE = Q("CGate", (0,), Q("XGate", 1))
MULTI = Q("CGate", (1, 2), Q("XGate", 0))
CASES = [
    ("CGate.eval_controls", [GATE, Q("Qubit", 1, 1)], {}),
    ("CGate.eval_controls", [GATE, Q("Qubit", 1, 0)], {}),
    ("CGate.eval_controls", [GATE, [1, 0]], {}),
    ("CGate.eval_controls", [GATE, [0, 1]], {}),
    ("CGate.eval_controls", [MULTI, Q("Qubit", 1, 1, 1)], {}),
    ("CGate.eval_controls", [MULTI, Q("Qubit", 1, 0, 1)], {}),
    (
        "CGate.eval_controls",
        [Q("physics.quantum.gate.CNotGate", 1, 0), Q("Qubit", 1, 1)],
        {},
    ),
]
