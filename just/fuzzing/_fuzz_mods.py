"""Differential fuzzer, part 7: cases for the newer modules (descriptions).

Kinds beyond the core ones: physics.quantum (abstract operators, spin
states, qubit circuits, Clebsch-Gordan coefficients), holonomic functions,
integral transforms, ``polytope_integrate``, stats distributions, plotting
series data, second quantization, beams and parsing. Each generator produces
inputs the module accepts (so the cases reach the algorithms, not argument
checks), and each node type has a ``build`` and a ``source`` here; the
operations on these kinds live in ``_fuzz_mods_ops``. ``_fuzz_gen`` merges
the tables below into its own.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import importlib
import random

from just.fuzzing._fuzz_gen import RATS, SYMBOLS, _weighted

# Extra symbols (the core generator never picks them).
SYMBOLS.update(
    {
        "t": {},
        "s": {},
        "a": {"positive": True},
        "b": {"positive": True},
        "j": {},
        "mm": {},
    }
)

# kind -> bela/SymPy submodules whose names a regression test needs.
SUBMODULES = {
    "quantum": ["physics.quantum", "physics.quantum.spin", "physics.quantum.gate",
                "physics.quantum.qubit", "physics.quantum.cg", "physics.quantum.qft"],
    "holonomic": ["holonomic"],
    "laplace": [], "ilaplace": [], "mellin": [], "fourier": [],
    "intpoly": ["integrals.intpoly", "geometry"],
    "stats": ["stats"],
    "plot": ["plotting.series"],
    "secondquant": ["physics.secondquant"],
    "beam": ["physics.continuum_mechanics.beam"],
    "parse": ["parsing.sympy_parser", "parsing.mathematica", "parsing.latex"],
}  # fmt: skip


def sub(M, path: str):
    return importlib.import_module(f"{M.__name__}.{path}")


def _small_scalar(rng):
    return _weighted(
        rng,
        [
            (4, lambda: ["int", rng.choice([2, 3, -1, 5])]),
            (1, lambda: ["rat", *rng.choice(RATS)]),
            (2, lambda: ["sym", rng.choice(["x", "y", "p"])]),
            (1, lambda: ["const", "I"]),
        ],
    )()


# -- physics.quantum -----------------------------------------------------------

QOPS = {
    "A": "Operator",
    "B": "Operator",
    "H": "HermitianOperator",
    "U": "UnitaryOperator",
}
QSTATES = ["psi", "phi"]


def qtree(rng, d):
    if d <= 0 or rng.random() < 0.3:
        return _weighted(
            rng,
            [
                (4, lambda: ["qop", rng.choice(list(QOPS))]),
                (2, lambda: ["qket", rng.choice(QSTATES)]),
                (1, lambda: ["qbra", rng.choice(QSTATES)]),
                (1.5, lambda: _small_scalar(rng)),
            ],
        )()
    k = _weighted(
        rng,
        [(4, "qmul"), (3, "qadd"), (3, "qcomm"), (1.5, "qacomm"), (1.5, "qdag"),
         (1.5, "qtp"), (0.7, "qinner"), (0.7, "qouter"), (1, "qpow")],
    )  # fmt: skip
    if k == "qdag":
        return [k, qtree(rng, d - 1)]
    if k == "qinner":
        return [k, ["qbra", rng.choice(QSTATES)], ["qket", rng.choice(QSTATES)]]
    if k == "qouter":
        return [k, ["qket", rng.choice(QSTATES)], ["qbra", rng.choice(QSTATES)]]
    if k == "qpow":
        return [k, qtree(rng, d - 1), ["int", rng.choice([2, 3, -1])]]
    return [k, qtree(rng, d - 1), qtree(rng, d - 1)]


JOPS = ["J2", "Jz", "Jx", "Jy", "Jplus", "Jminus"]


def jket(rng):
    basis = rng.choice(["Jz", "Jz", "Jx", "Jy"])
    if rng.random() < 0.15:
        return ["jket", basis, ["sym", "j"], ["sym", "mm"]]
    j2 = rng.choice([1, 1, 2, 2, 3, 4])
    m2 = rng.choice(range(-j2, j2 + 1, 2))
    half = lambda n: ["int", n // 2] if n % 2 == 0 else ["rat", n, 2]
    return ["jket", basis, half(j2), half(m2)]


def qspin(rng):
    ops = [["jop", rng.choice(JOPS)] for _ in range(rng.choice([0, 1, 1, 2, 3]))]
    ket = jket(rng)
    if rng.random() < 0.2:
        ket = ["qadd", ket, ["qmul", _small_scalar(rng), jket(rng)]]
    return ["qspin", ops, ket]


def qcg(rng):
    j1, j2 = rng.choice([1, 1, 2, 3]), rng.choice([1, 1, 2])
    j3 = rng.choice(range(abs(j1 - j2), j1 + j2 + 1, 2))
    m1 = rng.choice(range(-j1, j1 + 1, 2))
    m2 = rng.choice(range(-j2, j2 + 1, 2))
    m3 = m1 + m2 if rng.random() < 0.85 else -(m1 + m2)
    half = lambda n: ["int", n // 2] if n % 2 == 0 else ["rat", n, 2]
    cls = rng.choice(["CG", "CG", "Wigner3j"])
    return ["qcg", cls, *[half(v) for v in (j1, m1, j2, m2, j3, m3)]]


GATES1 = ["H", "X", "Y", "Z", "S", "T"]


def qcirc(rng):
    n = rng.choice([1, 2, 2, 3])
    gates = []
    for _ in range(rng.choice([1, 2, 3, 4])):
        if n >= 2 and rng.random() < 0.3:
            a, b = rng.sample(range(n), 2)
            gates.append(["gate", rng.choice(["CNOT", "SWAP"]), a, b])
        elif rng.random() < 0.08:
            gates.append(["gate", "QFT", 0, n])
        else:
            gates.append(["gate", rng.choice(GATES1), rng.randrange(n)])
    bits = "".join(rng.choice("01") for _ in range(n))
    return ["qcirc", n, gates, bits]


def quantum(rng, d):
    return _weighted(
        rng,
        [
            (5, lambda: qtree(rng, min(d, 3))),
            (3, lambda: qspin(rng)),
            (1, lambda: qcg(rng)),
            (3, lambda: qcirc(rng)),
        ],
    )()


def _q(M):
    return sub(M, "physics.quantum")


_BINARY = {"qmul", "qadd", "qpow", "qcomm", "qacomm", "qdag", "qtp", "qinner", "qouter"}


def _build_quantum(d, M, build):
    t = d[0]
    q = _q(M)
    if t == "qop":
        return getattr(q, QOPS[d[1]])(d[1])
    if t == "qket":
        return q.Ket(d[1])
    if t == "qbra":
        return q.Bra(d[1])
    a = [build(x, M) for x in d[1:]] if t in _BINARY else []
    if t == "qmul":
        return a[0] * a[1]
    if t == "qadd":
        return a[0] + a[1]
    if t == "qpow":
        return a[0] ** a[1]
    if t == "qcomm":
        return q.Commutator(a[0], a[1])
    if t == "qacomm":
        return q.AntiCommutator(a[0], a[1])
    if t == "qdag":
        return q.Dagger(a[0])
    if t == "qtp":
        return q.TensorProduct(a[0], a[1])
    if t == "qinner":
        return q.InnerProduct(a[0], a[1])
    if t == "qouter":
        return q.OuterProduct(a[0], a[1])
    spin = sub(M, "physics.quantum.spin")
    if t == "jop":
        return getattr(spin, d[1])
    if t == "jket":
        return getattr(spin, d[1] + "Ket")(build(d[2], M), build(d[3], M))
    if t == "qspin":
        out = build(d[2], M)
        for op in reversed(d[1]):
            out = build(op, M) * out
        return out
    if t == "qcg":
        cg = sub(M, "physics.quantum.cg")
        return getattr(cg, d[1])(*[build(x, M) for x in d[2:]])
    if t == "qcirc":
        gate = sub(M, "physics.quantum.gate")
        out = sub(M, "physics.quantum.qubit").Qubit(d[3])
        for g in reversed(d[2]):
            if g[1] == "QFT":
                out = sub(M, "physics.quantum.qft").QFT(g[2], g[3]) * out
            else:
                out = (
                    getattr(gate, g[1] + ("Gate" if g[1] in ("S", "T") else ""))(*g[2:])
                    * out
                )
        return out
    raise ValueError(t)


def _source_quantum(d, source):
    t = d[0]
    if t == "qop":
        return f"{QOPS[d[1]]}({d[1]!r})"
    if t in ("qket", "qbra"):
        return f"{'Ket' if t == 'qket' else 'Bra'}({d[1]!r})"
    a = [source(x) for x in d[1:]] if t in _BINARY else []
    fmt = {
        "qmul": "({0})*({1})", "qadd": "({0}) + ({1})", "qpow": "({0})**({1})",
        "qcomm": "Commutator({0}, {1})", "qacomm": "AntiCommutator({0}, {1})",
        "qdag": "Dagger({0})", "qtp": "TensorProduct({0}, {1})",
        "qinner": "InnerProduct({0}, {1})", "qouter": "OuterProduct({0}, {1})",
    }  # fmt: skip
    if t in fmt:
        return fmt[t].format(*a)
    if t == "jop":
        return d[1]
    if t == "jket":
        return f"{d[1]}Ket({source(d[2])}, {source(d[3])})"
    if t == "qspin":
        return "*".join([o[1] for o in d[1]] + [f"({source(d[2])})"])
    if t == "qcg":
        return f"{d[1]}({', '.join(source(x) for x in d[2:])})"
    if t == "qcirc":
        parts = []
        for g in d[2]:
            if g[1] == "QFT":
                parts.append(f"QFT({g[2]}, {g[3]})")
            else:
                name = g[1] + ("Gate" if g[1] in ("S", "T") else "")
                parts.append(f"{name}({', '.join(map(str, g[2:]))})")
        return "*".join(parts + [f"Qubit({d[3]!r})"])
    raise ValueError(t)


# -- holonomic -----------------------------------------------------------------


def holo_expr(rng, d):
    """A holonomic expression in x (closed under +, * and these functions)."""
    if d <= 0 or rng.random() < 0.25:
        return _weighted(
            rng,
            [
                (3, lambda: ["fn", rng.choice(["exp", "sin", "cos", "sinh", "cosh"]),
                             ["mul", ["int", rng.choice([1, 2, -1, 3])], ["sym", "x"]]]),
                (1, lambda: ["fn", rng.choice(["atan", "erf", "asin"]), ["sym", "x"]]),
                (1, lambda: ["fn", "log", ["add", ["int", 1], ["sym", "x"]]]),
                (1, lambda: ["pow", ["add", ["int", 1], ["sym", "x"]],
                             ["rat", *rng.choice([(1, 2), (-1, 2), (1, 3)])]]),
                (2, lambda: ["sym", "x"]),
                (1.5, lambda: ["int", rng.choice([1, 2, 3, -1])]),
            ],
        )()  # fmt: skip
    k = rng.choice(["add", "mul", "mul"])
    return [k, holo_expr(rng, d - 1), holo_expr(rng, d - 1)]


def holonomic(rng, d):
    return ["holo", holo_expr(rng, min(d, 2))]


# -- integral transforms -------------------------------------------------------


def _tvar():
    return ["sym", "t"]


def laplace_expr(rng, d):
    def term():
        f = [["int", rng.choice([1, 1, 2, 3, -1])]]
        if rng.random() < 0.5:
            f.append(["pow", _tvar(), ["int", rng.choice([1, 2, 3])]])
        if rng.random() < 0.5:
            c = ["sym", "a"] if rng.random() < 0.4 else ["int", rng.choice([1, 2, 3])]
            f.append(["fn", "exp", ["neg", ["mul", c, _tvar()]]])
        r = rng.random()
        if r < 0.35:
            c = ["sym", "b"] if rng.random() < 0.3 else ["int", rng.choice([1, 2, 3])]
            f.append(
                ["fn", rng.choice(["sin", "cos", "sinh", "cosh"]), ["mul", c, _tvar()]]
            )
        elif r < 0.45:
            f.append(["fn", "Heaviside", ["sub", _tvar(), ["int", rng.choice([1, 2])]]])
        elif r < 0.5:
            f.append(
                ["fn", "DiracDelta", ["sub", _tvar(), ["int", rng.choice([0, 1, 2])]]]
            )
        elif r < 0.55:
            f.append(["fn", rng.choice(["sqrt", "log", "erf"]), _tvar()])
        return ["mul", *f] if len(f) > 1 else f[0]

    terms = [term() for _ in range(rng.choice([1, 1, 2, 3]))]
    return ["add", *terms] if len(terms) > 1 else terms[0]


def _svar():
    return ["sym", "s"]


def ilaplace_expr(rng, d):
    def term():
        c = ["int", rng.choice([1, 2, 3, -1, 5])]
        k = rng.random()
        if k < 0.35:
            a = (
                ["sym", "a"]
                if rng.random() < 0.3
                else ["int", rng.choice([0, 1, 2, -3])]
            )
            den = ["pow", ["add", _svar(), a], ["int", rng.choice([1, 1, 2, 3])]]
            return ["div", c, den]
        if k < 0.6:
            b = ["int", rng.choice([1, 4, 9])] if rng.random() < 0.8 else ["sym", "b"]
            num = rng.choice([_svar(), c])
            return ["div", num, ["add", ["pow", _svar(), ["int", 2]], b]]
        if k < 0.75:
            return [
                "div",
                ["fn", "exp", ["neg", ["mul", ["int", rng.choice([1, 2])], _svar()]]],
                _svar(),
            ]
        if k < 0.9:
            p = [["add", _svar(), ["int", v]] for v in rng.sample([0, 1, 2, 3, -1], 2)]
            return ["div", c, ["mul", *p]]
        return ["pow", _svar(), ["rat", -1, 2]]

    terms = [term() for _ in range(rng.choice([1, 1, 2]))]
    return ["add", *terms] if len(terms) > 1 else terms[0]


def mellin_expr(rng, d):
    return rng.choice(
        [
            ["fn", "exp", ["neg", _tvar()]],
            ["mul", ["pow", _tvar(), ["int", rng.choice([1, 2])]], ["fn", "exp", ["neg", _tvar()]]],
            ["div", ["int", 1], ["add", ["int", 1], _tvar()]],
            ["div", ["int", 1], ["add", ["int", 1], ["pow", _tvar(), ["int", 2]]]],
            ["fn", "Heaviside", ["sub", ["int", 1], _tvar()]],
            ["mul", ["fn", "Heaviside", ["sub", ["int", 1], _tvar()]], ["pow", _tvar(), ["sym", "a"]]],
            ["fn", "exp", ["neg", ["pow", _tvar(), ["int", 2]]]],
            ["fn", "sin", _tvar()],
            ["fn", "log", ["add", ["int", 1], _tvar()]],
            ["div", ["int", 1], ["pow", ["add", ["int", 1], _tvar()], ["int", 2]]],
        ]
    )  # fmt: skip


def fourier_expr(rng, d):
    a = ["sym", "a"] if rng.random() < 0.4 else ["int", rng.choice([1, 2])]
    return rng.choice(
        [
            ["fn", "exp", ["neg", ["mul", a, ["pow", _tvar(), ["int", 2]]]]],
            ["mul", ["fn", "Heaviside", _tvar()], ["fn", "exp", ["neg", ["mul", a, _tvar()]]]],
            ["fn", "exp", ["neg", ["mul", a, ["fn", "Abs", _tvar()]]]],
            ["div", ["int", 1], ["add", ["pow", _tvar(), ["int", 2]], ["int", 1]]],
            ["mul", _tvar(), ["fn", "exp", ["neg", ["pow", _tvar(), ["int", 2]]]]],
            ["fn", "DiracDelta", ["sub", _tvar(), ["int", rng.choice([0, 1])]]],
            ["mul", ["fn", "cos", _tvar()], ["fn", "exp", ["neg", ["pow", _tvar(), ["int", 2]]]]],
        ]
    )  # fmt: skip


# -- polytope_integrate --------------------------------------------------------


def _hull(pts):
    pts = sorted(set(pts))
    if len(pts) <= 2:
        return pts

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in pts:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(pts):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def intpoly(rng, d):
    while True:
        pts = [
            (rng.randint(-2, 3), rng.randint(-2, 3)) for _ in range(rng.randint(3, 6))
        ]
        hull = _hull(pts)
        if len(hull) >= 3:
            break
    if rng.random() < 0.3:
        hull = hull[::-1]
    terms = []
    for _ in range(rng.randint(1, 3)):
        mono = [["int", rng.choice([1, 1, 2, -3])]]
        for g in ("x", "y"):
            e = rng.choice([0, 0, 1, 2, 3])
            if e:
                mono.append(["pow", ["sym", g], ["int", e]])
        terms.append(["mul", *mono] if len(mono) > 1 else mono[0])
    body = ["add", *terms] if len(terms) > 1 else terms[0]
    return ["polygon", [list(p) for p in hull], body]


# -- stats -----------------------------------------------------------------------


def _pos(rng):
    return _weighted(
        rng,
        [(4, lambda: ["int", rng.choice([1, 2, 3])]), (1, lambda: ["rat", rng.choice([1, 3]), 2]),
         (1.5, lambda: ["sym", "p"])],
    )()  # fmt: skip


def _real(rng):
    return _weighted(
        rng,
        [(4, lambda: ["int", rng.choice([0, 1, -1, 2])]), (1, lambda: ["sym", "r"])],
    )()


def _prob(rng):
    return ["rat", *rng.choice([(1, 2), (1, 3), (2, 3), (1, 4)])]


DISTS = {
    "Normal": lambda rng: [_real(rng), _pos(rng)],
    "Exponential": lambda rng: [_pos(rng)],
    "Uniform": lambda rng: [["int", 0], ["int", rng.choice([1, 2, 3])]],
    "Gamma": lambda rng: [_pos(rng), _pos(rng)],
    "Beta": lambda rng: [_pos(rng), _pos(rng)],
    "ChiSquared": lambda rng: [["int", rng.choice([1, 2, 3, 4])]],
    "Laplace": lambda rng: [_real(rng), _pos(rng)],
    "Logistic": lambda rng: [_real(rng), _pos(rng)],
    "Erlang": lambda rng: [["int", rng.choice([1, 2, 3])], _pos(rng)],
    "Rayleigh": lambda rng: [_pos(rng)],
    "Poisson": lambda rng: [_pos(rng)],
    "Geometric": lambda rng: [_prob(rng)],
    "Binomial": lambda rng: [["int", rng.choice([1, 2, 3, 4])], _prob(rng)],
    "Bernoulli": lambda rng: [_prob(rng)],
    "Die": lambda rng: [["int", rng.choice([2, 4, 6])]],
    "Hypergeometric": lambda rng: [["int", 5], ["int", 3], ["int", 2]],
}


def stats(rng, d):
    name = rng.choice(list(DISTS))
    return ["rv", name, *DISTS[name](rng)]


# -- plotting --------------------------------------------------------------------

PLOT_FUNCS = ["sin", "cos", "exp", "log", "sqrt", "tan", "Abs", "atan", "sinh", "floor"]


def plot_expr(rng, d):
    if d <= 0 or rng.random() < 0.3:
        return (
            ["sym", "x"] if rng.random() < 0.6 else ["int", rng.choice([1, 2, -1, 3])]
        )
    k = rng.choice(["add", "mul", "fn", "fn", "pow", "div"])
    if k == "fn":
        return ["fn", rng.choice(PLOT_FUNCS), plot_expr(rng, d - 1)]
    if k == "pow":
        return ["pow", plot_expr(rng, d - 1), ["int", rng.choice([2, 3, -1])]]
    return [k, plot_expr(rng, d - 1), plot_expr(rng, d - 1)]


def plot(rng, d):
    a = rng.choice([-5, -2, -1, 0])
    b = a + rng.choice([1, 2, 5, 10])
    n = rng.choice([5, 10, 20])
    if rng.random() < 0.25:
        return ["plotpar", plot_expr(rng, 2), plot_expr(rng, 2), a, b, n]
    return ["plot1d", plot_expr(rng, min(d, 3)), a, b, n]


# -- secondquant -----------------------------------------------------------------

SQ_INDICES = {"i": "below_fermi", "j": "below_fermi", "a": "above_fermi",
              "b": "above_fermi", "p": None, "q": None}  # fmt: skip


def secondquant(rng, d):
    def op():
        return ["sqop", rng.choice(["F", "Fd"]), rng.choice(list(SQ_INDICES))]

    n = rng.choice([2, 2, 3, 4])
    body = ["sqmul", *[op() for _ in range(n)]]
    r = rng.random()
    if r < 0.25:
        body = ["sqNO", body]
    elif r < 0.4:
        body = ["sqadd", body, ["sqmul", *[op() for _ in range(2)]]]
    elif r < 0.5:
        i, j = rng.sample(list(SQ_INDICES), 2)
        body = ["sqmul", ["sqdelta", i, j], *body[1:]]
    elif r < 0.6:
        body = ["sqcomm", op(), op()]
    return body


def _sq_index(M, name):
    kind = SQ_INDICES[name]
    return M.Symbol(name, **({kind: True} if kind else {}))


def _build_sq(d, M, build):
    sq = sub(M, "physics.secondquant")
    t = d[0]
    if t == "sqop":
        return getattr(sq, d[1])(_sq_index(M, d[2]))
    if t == "sqdelta":
        return M.KroneckerDelta(_sq_index(M, d[1]), _sq_index(M, d[2]))
    a = [build(x, M) for x in d[1:]]
    if t == "sqmul":
        out = a[0]
        for v in a[1:]:
            out = out * v
        return out
    if t == "sqadd":
        return a[0] + a[1]
    if t == "sqNO":
        return sq.NO(a[0])
    if t == "sqcomm":
        return sq.Commutator(a[0], a[1])
    raise ValueError(t)


def _source_sq(d, source):
    t = d[0]
    if t == "sqop":
        return f"{d[1]}({d[2]})"
    if t == "sqdelta":
        return f"KroneckerDelta({d[1]}, {d[2]})"
    a = [source(x) for x in d[1:]]
    if t == "sqmul":
        return "*".join(f"({v})" for v in a)
    if t == "sqadd":
        return f"{a[0]} + {a[1]}"
    if t == "sqNO":
        return f"NO({a[0]})"
    if t == "sqcomm":
        return f"Commutator({a[0]}, {a[1]})"
    raise ValueError(t)


# -- continuum mechanics ---------------------------------------------------------


def beam(rng, d):
    L = rng.choice([2, 3, 4, 6, 10])
    E = ["sym", "x"] if rng.random() < 0.5 else ["int", rng.choice([1, 2, 200])]
    I = ["sym", "y"] if rng.random() < 0.5 else ["int", rng.choice([1, 3])]
    supports = rng.choice(
        ["ss", "ss", "cant", "overhang"] if L >= 3 else ["ss", "cant"]
    )
    loads = []
    for _ in range(rng.choice([1, 1, 2, 3])):
        v = (
            ["int", rng.choice([-10, -5, -1, 2, 4])]
            if rng.random() < 0.8
            else ["sym", "p"]
        )
        order = rng.choice([-1, -1, -2, 0, 0, 1])
        start = rng.randint(0, L - 1) if order >= 0 else rng.randint(0, L)
        end = rng.randint(start + 1, L) if order >= 0 else None
        loads.append(["load", v, start, order, end])
    return ["beam", L, E, I, supports, loads]


def _beam_supports(kind, L):
    if kind == "ss":
        return [(0, "pin"), (L, "roller")]
    if kind == "cant":
        return [(0, "fixed")]
    return [(0, "pin"), (L - 1, "roller")]


def _build_beam(d, M, build):
    bm = sub(M, "physics.continuum_mechanics.beam")
    _, L, E, I, kind, loads = d
    b = bm.Beam(L, build(E, M), build(I, M))
    reactions = []
    for loc, typ in _beam_supports(kind, L):
        r = b.apply_support(loc, typ)
        reactions.extend(r if isinstance(r, tuple) else [r])
    for _, v, start, order, end in loads:
        if end is None:
            b.apply_load(build(v, M), start, order)
        else:
            b.apply_load(build(v, M), start, order, end=end)
    b.solve_for_reaction_loads(*reactions)
    return b


def _source_beam(d, source):
    """Statements building the beam as ``E`` (regression tests ``exec`` them)."""
    _, L, E, I, kind, loads = d
    lines = [f"E = Beam({L}, {source(E)}, {source(I)})", "R = []"]
    for loc, typ in _beam_supports(kind, L):
        lines.append(f"v = E.apply_support({loc}, {typ!r})")
        lines.append("R += list(v) if isinstance(v, tuple) else [v]")
    for _, v, s, o, e in loads:
        end = f", end={e}" if e is not None else ""
        lines.append(f"E.apply_load({source(v)}, {s}, {o}{end})")
    lines.append("E.solve_for_reaction_loads(*R)")
    return "\n".join(lines)


# -- parsing ---------------------------------------------------------------------

PARSE_FUNCS = ["sin", "cos", "tan", "exp", "log", "sqrt", "asin", "atan", "sinh", "Abs"]
PARSE_STYLES = ["expr", "expr", "implicit", "noeval", "latex", "latex", "mathematica"]


def parse_expr_desc(rng, d):
    if d <= 0 or rng.random() < 0.25:
        return _weighted(
            rng,
            [
                (5, lambda: ["sym", rng.choice(["x", "y", "z"])]),
                (3, lambda: ["int", rng.choice([0, 1, 2, 3, 10, 12])]),
                (1, lambda: ["rat", *rng.choice([(1, 2), (2, 3)])]),
                (0.5, lambda: ["float", rng.choice(["0.5", "2.25"]), None]),
                (1, lambda: ["const", rng.choice(["pi", "E"])]),
            ],
        )()
    k = _weighted(rng, [(3, "add"), (3, "mul"), (1.5, "sub"), (2, "div"), (2, "pow"),
                        (1, "neg"), (3, "fn")])  # fmt: skip
    s = lambda: parse_expr_desc(rng, d - 1)
    if k == "fn":
        return ["fn", rng.choice(PARSE_FUNCS), s()]
    if k == "neg":
        return ["neg", s()]
    if k == "pow":
        return ["pow", s(), ["int", rng.choice([2, 3])] if rng.random() < 0.7 else s()]
    return [k, s(), s()]


def parse(rng, d):
    return ["ptext", rng.choice(PARSE_STYLES), parse_expr_desc(rng, min(d, 3))]


_PREC = {"add": 1, "sub": 1, "mul": 2, "div": 2, "neg": 3, "pow": 4}


def render(d, style: str) -> str:
    """Library-independent input text for ``d`` in a parser's syntax."""
    t = d[0]
    if style in ("expr", "implicit", "noeval"):
        style = "py"

    def par(c, mine, right=False):
        txt = render(c, style)
        p = _PREC.get(c[0], 9)
        if c[0] in ("int", "float") and txt.startswith("-") or c[0] == "rat":
            p = 2 if c[0] == "rat" else 3
        if p < mine or (right and p == mine) or (mine == 4 and p == 4):
            return "(" + txt + ")" if style != "latex" else r"\left(" + txt + r"\right)"
        return txt

    if t == "sym":
        return d[1]
    if t == "int":
        return str(d[1])
    if t == "float":
        return d[1]
    if t == "rat":
        if style == "latex":
            return rf"\frac{{{d[1]}}}{{{d[2]}}}"
        return f"{d[1]}/{d[2]}"
    if t == "const":
        return {"py": {"pi": "pi", "E": "E"}, "latex": {"pi": r"\pi", "E": "e"},
                "mathematica": {"pi": "Pi", "E": "E"}}[style][d[1]]  # fmt: skip
    if t == "add":
        return f"{par(d[1], 1)} + {par(d[2], 1)}"
    if t == "sub":
        return f"{par(d[1], 1)} - {par(d[2], 1, True)}"
    if t == "mul":
        sep = {"py": "*", "latex": r" \cdot ", "mathematica": "*"}[style]
        return f"{par(d[1], 2)}{sep}{par(d[2], 2, True)}"
    if t == "div":
        if style == "latex":
            return rf"\frac{{{render(d[1], style)}}}{{{render(d[2], style)}}}"
        return f"{par(d[1], 2)}/{par(d[2], 2, True)}"
    if t == "neg":
        return f"-{par(d[1], 3)}"
    if t == "pow":
        if style == "latex":
            return f"{par(d[1], 4)}^{{{render(d[2], style)}}}"
        op = "**" if style == "py" else "^"
        return f"{par(d[1], 4)}{op}{par(d[2], 4)}"
    if t == "fn":
        a = render(d[2], style)
        if style == "py":
            return f"{d[1]}({a})"
        if style == "mathematica":
            name = {"sin": "Sin", "cos": "Cos", "tan": "Tan", "exp": "Exp", "log": "Log",
                    "sqrt": "Sqrt", "asin": "ArcSin", "atan": "ArcTan", "sinh": "Sinh",
                    "Abs": "Abs"}[d[1]]  # fmt: skip
            return f"{name}[{a}]"
        if d[1] == "sqrt":
            return rf"\sqrt{{{a}}}"
        if d[1] == "exp":
            return f"e^{{{a}}}"
        if d[1] == "Abs":
            return rf"\left|{a}\right|"
        name = {"asin": r"\arcsin", "atan": r"\arctan"}.get(d[1], "\\" + d[1])
        return rf"{name}{{\left({a}\right)}}"
    raise ValueError(t)


# -- tables merged into _fuzz_gen ------------------------------------------------

GENERATORS = {
    "quantum": quantum,
    "holonomic": holonomic,
    "laplace": lambda rng, d: ["xf", laplace_expr(rng, d)],
    "ilaplace": lambda rng, d: ["xf", ilaplace_expr(rng, d)],
    "mellin": lambda rng, d: ["xf", mellin_expr(rng, d)],
    "fourier": lambda rng, d: ["xf", fourier_expr(rng, d)],
    "intpoly": intpoly,
    "stats": stats,
    "plot": plot,
    "secondquant": secondquant,
    "beam": beam,
    "parse": parse,
}
KINDS = [
    (5, "quantum"), (2, "holonomic"), (1.5, "laplace"), (1, "ilaplace"),
    (0.7, "mellin"), (0.8, "fourier"), (1, "intpoly"), (3, "stats"), (1.5, "plot"),
    (2, "secondquant"), (1.5, "beam"), (3, "parse"),
]  # fmt: skip
PRINT = [(2, "srepr"), (1, "str"), (1, "latex"), (1, "pretty_unicode")]
OPS = {
    "quantum": PRINT + [(1, "pretty_ascii"), (3, "q_qapply"), (2, "q_dagger"), (2, "q_doit"),
                        (2, "q_expand_comm"), (1.5, "q_tp_simp"), (1, "q_tp_expand"),
                        (2, "q_represent"), (1, "q_rewrite"), (1, "q_measure"),
                        (1, "expand")],
    "holonomic": [(2, "holo_str"), (2, "holo_to_expr"), (2, "holo_series"),
                  (1, "holo_add"), (1, "holo_mul"), (1, "holo_diff"),
                  (1, "holo_integrate"), (1, "holo_sequence")],
    "laplace": [(3, "laplace"), (2, "laplace_nc"), (1, "srepr")],
    "ilaplace": [(3, "inverse_laplace"), (1, "srepr")],
    "mellin": [(3, "mellin")],
    "fourier": [(2, "fourier"), (1, "inverse_fourier"), (1, "sine_transform"),
                (1, "cosine_transform")],
    "intpoly": [(3, "intpoly"), (1, "intpoly_list")],
    "stats": [(1, "srepr"), (1, "str"), (2, "st_density"), (2, "st_cdf"), (2, "st_E"),
              (2, "st_variance"), (1.5, "st_P"), (1, "st_moment"), (1, "st_sample"),
              (1, "st_E_expr")],
    "plot": [(3, "plot_points"), (1, "str")],
    "secondquant": PRINT + [(3, "sq_wicks"), (2, "sq_wicks_full"), (2, "sq_evaluate_deltas"),
                            (1.5, "sq_doit"), (1, "expand")],
    "beam": [(2, "beam_reactions"), (2, "beam_shear"), (2, "beam_moment"), (1, "beam_slope"),
             (1, "beam_deflection"), (1, "beam_load")],
    "parse": [(4, "parse"), (1, "parse_str")],
}  # fmt: skip
# Additions to core kinds' operation tables.
CORE_OPS = {
    "matrix": [
        (1, "adjugate"), (1, "nullspace"), (1, "columnspace"), (1, "eigenvects"),
        (1, "LUdecomposition"), (1, "echelon_form"), (0.5, "trace"),
        (0.7, "cofactor_matrix"), (0.7, "jordan_form"), (0.7, "QRdecomposition"),
        (0.5, "is_diagonalizable"), (0.5, "diagonalize"), (0.5, "cholesky"),
        (0.5, "matrix_exp"), (0.5, "singular_values"), (0.5, "rowspace"),
    ],
    "poly": [
        (1, "subs"), (0.5, "xreplace"), (1, "poly_tuple"), (1, "poly_eval"),
        (1, "poly_compose"), (1, "poly_as_expr"), (1, "free_symbols"),
        (1, "poly_eq_expr"), (1, "args"), (1, "poly_matrix"), (1, "diff"),
        (0.5, "poly_integrate"), (0.5, "pretty_unicode"),
    ],
}  # fmt: skip

_QUANTUM_NODES = {"qop", "qket", "qbra", "qmul", "qadd", "qpow", "qcomm", "qacomm",
                  "qdag", "qtp", "qinner", "qouter", "jop", "jket", "qspin", "qcg",
                  "qcirc"}  # fmt: skip
_SQ_NODES = {"sqop", "sqdelta", "sqmul", "sqadd", "sqNO", "sqcomm"}
NODES = _QUANTUM_NODES | _SQ_NODES | {"holo", "xf", "polygon", "rv", "plot1d",
                                      "plotpar", "beam", "ptext"}  # fmt: skip


def build(d, M, build_any):
    t = d[0]
    if t in _QUANTUM_NODES:
        return _build_quantum(d, M, build_any)
    if t in _SQ_NODES:
        return _build_sq(d, M, build_any)
    if t == "holo":
        h = sub(M, "holonomic")
        return h.expr_to_holonomic(build_any(d[1], M), M.Symbol("x"))
    if t == "xf":
        return build_any(d[1], M)
    if t == "polygon":
        pts = [M.Point(*p) for p in d[1]]
        return (M.Polygon(*pts), build_any(d[2], M))
    if t == "rv":
        st = sub(M, "stats")
        return getattr(st, d[1])("X", *[build_any(a, M) for a in d[2:]])
    if t == "plot1d":
        ps = sub(M, "plotting.series")
        x = M.Symbol("x")
        return ps.LineOver1DRangeSeries(
            build_any(d[1], M), (x, d[2], d[3]), nb_of_points=d[4], adaptive=False
        )
    if t == "plotpar":
        ps = sub(M, "plotting.series")
        x = M.Symbol("x")
        return ps.Parametric2DLineSeries(
            build_any(d[1], M), build_any(d[2], M), (x, d[3], d[4]),
            nb_of_points=d[5], adaptive=False,
        )  # fmt: skip
    if t == "beam":
        return _build_beam(d, M, build_any)
    if t == "ptext":
        return render(d[2], d[1])
    raise ValueError(f"unknown description {t!r}")


def source(d, source_any) -> str:
    t = d[0]
    if t in _QUANTUM_NODES:
        return _source_quantum(d, source_any)
    if t in _SQ_NODES:
        return _source_sq(d, source_any)
    if t == "holo":
        return f"expr_to_holonomic({source_any(d[1])}, x)"
    if t == "xf":
        return source_any(d[1])
    if t == "polygon":
        pts = ", ".join(f"Point({p[0]}, {p[1]})" for p in d[1])
        return f"(Polygon({pts}), {source_any(d[2])})"
    if t == "rv":
        return f"{d[1]}('X', {', '.join(source_any(a) for a in d[2:])})"
    if t == "plot1d":
        return (
            f"LineOver1DRangeSeries({source_any(d[1])}, (x, {d[2]}, {d[3]}), "
            f"nb_of_points={d[4]}, adaptive=False)"
        )
    if t == "plotpar":
        return (
            f"Parametric2DLineSeries({source_any(d[1])}, {source_any(d[2])}, "
            f"(x, {d[3]}, {d[4]}), nb_of_points={d[5]}, adaptive=False)"
        )
    if t == "beam":
        return _source_beam(d, source_any)
    if t == "ptext":
        return repr(render(d[2], d[1]))
    raise ValueError(f"unknown description {t!r}")


def sq_symbols(d) -> list[str]:
    """Index symbols a secondquant description uses (they carry assumptions)."""
    out = set()

    def walk(n):
        if isinstance(n, list) and n:
            if n[0] == "sqop":
                out.add(n[2])
            elif n[0] == "sqdelta":
                out.update(n[1:])
            else:
                for a in n[1:]:
                    walk(a)

    walk(d)
    return sorted(out)


def _rng_check():  # pragma: no cover - quick manual smoke test
    rng = random.Random(0)
    for k, g in GENERATORS.items():
        print(k, g(rng, 3))
