"""Parameterized quantum circuits, as in Qiskit's ``ParameterExpression``.

Variational quantum algorithms (VQE, QAOA, quantum machine learning) build a
circuit whose gate angles are symbolic expressions of trainable parameters,
simplify those angles as the transpiler merges and rewrites gates, then bind
numbers to the parameters thousands of times during optimization and take
gradients. Qiskit first did this with SymPy, then switched to SymEngine for
speed, and in 2025 replaced both with its own symbolic expression library
written in Rust. A fast, SymPy-compatible library usable from Python and C is
what they ended up building themselves.

This script builds a hardware-efficient ansatz over ``--size`` qubits (with
as many layers): rotation angles that are linear combinations and products of
parameters, merges adjacent rotations on each qubit the way a transpiler
does, serializes and parses the angles back (as Qiskit's QPY format did
through SymPy), takes every angle's gradient, and binds a sweep of parameter
values.

    python examples/workloads/qiskit_params.py --backend sympy --size 6

``--backend qiskit`` runs the same circuit on Qiskit's own Rust-backed
``Parameter``/``ParameterExpression`` (Qiskit 2.x), for the steps it
supports: it has no ``simplify`` (merged angles are only added) and no text
round trip (that phase is skipped). Its printed results differ, so compare
backends by ``values``: a fingerprint of the bound numbers alone, which must
agree everywhere. Qiskit is not a project dependency; run it with
``uv run --with qiskit python examples/workloads/qiskit_params.py --backend
qiskit`` (``just workloads qiskit_params --qiskit`` does this).
"""

import hashlib

from _common import Timer, module, parse, report


class SymPyOps:
    """Angle algebra through SymPy or bela."""

    def __init__(self, backend):
        self.sp = module(backend)

    def symbols(self, names):
        return self.sp.symbols(names, real=True)

    def half(self):
        return self.sp.Rational(1, 2)

    def merge(self, a, b):
        return self.sp.simplify(a + b)

    def finish(self, angle):
        return self.sp.expand(angle)

    def round_trip(self, angles):
        sp = self.sp
        parsed = [
            sp.sympify(str(a), locals={s.name: s for s in a.free_symbols})
            for a in angles
        ]
        return all(p == a for p, a in zip(parsed, angles))

    def parameters(self, angles):
        return sorted(set().union(*(a.free_symbols for a in angles)), key=str)

    def diff(self, angle, p):
        return self.sp.diff(angle, p)

    def bind(self, angle, values):
        return float(angle.subs({p: self.sp.Rational(n, 10) for p, n in values.items()}))


class QiskitOps:
    """Angle algebra through Qiskit's ParameterExpression."""

    def __init__(self):
        from qiskit.circuit import Parameter

        self.Parameter = Parameter

    def symbols(self, names):
        if ":" in names:
            stem, n = names.split(":")
            return [self.Parameter(f"{stem}{i}") for i in range(int(n))]
        return [self.Parameter(n) for n in names.split()]

    def half(self):
        return 0.5

    def merge(self, a, b):
        return a + b  # Qiskit has no simplify; its transpiler only adds angles

    def finish(self, angle):
        return angle

    def round_trip(self, angles):
        return None  # Qiskit no longer serializes through text parsing

    def parameters(self, angles):
        names = {}
        for a in angles:
            for p in getattr(a, "parameters", ()):
                names[p.name] = p
        return [names[n] for n in sorted(names)]

    def diff(self, angle, p):
        return angle.gradient(p) if p in angle.parameters else 0

    def bind(self, angle, values):
        mine = {p: n / 10 for p, n in values.items() if p in angle.parameters}
        return float(angle.bind(mine))



def main():
    args = parse(
        __doc__.splitlines()[0],
        "qubits (also the number of layers)",
        6,
        backends=("sympy_bela", "sympy", "qiskit"),
    )
    ops = QiskitOps() if args.backend == "qiskit" else SymPyOps(args.backend)
    qubits = layers = int(args.size)
    theta = ops.symbols(f"theta:{qubits * layers * 2}")
    gamma, beta = ops.symbols("gamma beta")
    t = Timer()

    with t("build ansatz"):
        circuit = []  # (qubits, axis, angle)
        k = 0
        for layer in range(layers):
            for q in range(qubits):
                a, b = theta[k], theta[k + 1]
                k += 2
                circuit.append(((q,), "z", 2 * a + gamma / (layer + 1)))
                circuit.append(((q,), "y", a - b + ops.half() * beta))
                circuit.append(((q,), "z", b * gamma - a / 3))
            if layer % 2:  # entangling ZZ rotations after every other layer
                for q in range(qubits - 1):
                    circuit.append(((q, q + 1), "zz", gamma * (theta[q] - theta[q + 1])))

    # Qiskit only adds merged angles (no simplify): not the same work, so its
    # phase has its own name and stays out of like-for-like comparisons.
    merge_phase = "merge (add only)" if args.backend == "qiskit" else "merge rotations"
    with t(merge_phase):
        # Like a transpiler pass: a rotation merges into the previous gate on
        # the same qubits when that gate has the same axis.
        merged, last = [], {}
        for wires, axis, angle in circuit:
            prev = {last.get(w) for w in wires}
            i = prev.pop() if len(prev) == 1 else None
            if i is not None and merged[i][0] == wires and merged[i][1] == axis:
                merged[i] = (wires, axis, ops.merge(merged[i][2], angle))
                continue
            merged.append((wires, axis, angle))
            for w in wires:
                last[w] = len(merged) - 1
        angles = [ops.finish(angle) for _, _, angle in merged]

    if args.backend != "qiskit":
        with t("serialize and parse"):
            round_trip = ops.round_trip(angles)
    else:
        round_trip = None

    with t("gradients"):
        params = ops.parameters(angles)
        gradients = [[ops.diff(angle, p) for p in params] for angle in angles]

    with t("bind parameter sweep"):
        bound = []
        for step in range(20):
            values = {p: step + i % 7 for i, p in enumerate(params)}
            bound.append([ops.bind(angle, values) for angle in angles])

    # Rounded, with -0.0 and 0.0 alike, so float binding (Qiskit) and exact
    # binding (SymPy, bela) give the same fingerprint for the same numbers.
    numbers = [[round(x, 9) + 0.0 for x in row] for row in bound]
    values = hashlib.sha256(repr(numbers).encode()).hexdigest()[:16]
    report(
        args,
        t,
        [angles, round_trip, gradients, [[round(x, 12) for x in row] for row in bound]],
        gates=len(circuit),
        merged=len(merged),
        parameters=len(params),
        values=values,
    )


if __name__ == "__main__":
    main()
