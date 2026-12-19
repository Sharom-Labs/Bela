"""Seeded small constructions with independently known invariants."""

from random import Random


def generate():
    rng = Random(1616)
    for j in range(36):
        n = 3 + j % 2
        eig = rng.sample(range(-6, 7), n)
        model = j % 3
        blocks = [[v, 1] for v in eig]
        if model != 0:
            blocks[1][0] = blocks[0][0]
        if model == 2:
            blocks = [[eig[0], 2], *blocks[2:]]
        shears = []
        for _ in range(n + 1):
            a, b = rng.sample(range(n), 2)
            shears.append([a, b, rng.choice([-3, -1, 1, 2])])
        for op in ("eigenvals", "eigenvects", "jordan_form", "diagonalize"):
            yield {"op": op, "blocks": blocks, "shears": shears}
    for a in range(1, 9):
        for op in ("summation", "sumdo", "product", "proddo"):
            for model in ("polynomial", "telescoping", "alternating", "dependent"):
                yield {"op": op, "model": model, "a": a, "lower": 1 + a % 3}
        for op in ("product", "proddo"):
            for numer in (1, 3):
                yield {"op": op, "model": "phase", "a": a, "numer": numer, "lower": 1}
    for a in range(1, 5):
        for side in ("+", "-"):
            for model in ("flat", "oscillatory", "exp", "cos", "sin"):
                for op in ("limit", "series", "nseries"):
                    yield {
                        "op": op,
                        "model": model,
                        "a": a,
                        "side": side,
                        "power": 1 + a % 2,
                        "order": 3 + a % 3,
                    }


def matrix_input(m, c):
    n = sum(k for _, k in c["blocks"])
    a = m.zeros(n)
    i = 0
    for v, k in c["blocks"]:
        for j in range(i, i + k):
            a[j, j] = v
            if j + 1 < i + k:
                a[j, j + 1] = 1
        i += k
    # Conjugate by I+cE_ij, inverse I-cE_ij; neither producer's
    # eigensolver nor matrix inversion is used to construct the input.
    for i, j, v in c["shears"]:
        p, q = m.eye(n), m.eye(n)
        p[i, j], q[i, j] = v, -v
        a = p * a * q
    return a


def discrete_term(m, c, k, n):
    a = c["a"]
    model = c["model"]
    if model == "polynomial":
        return k**2 + a * k + 1
    if model == "telescoping":
        return (k + a + 1) / (k + a)
    if model == "alternating":
        return (-1) ** k
    if model == "phase":
        return (-k - a) ** m.Rational(c["numer"], 2)
    return (n + 1) ** k


def essential_input(m, c):
    x = m.Symbol("x")
    t = x if c["side"] == "+" or c["power"] % 2 == 0 else -x
    t = m.exp(-c["a"] / t ** c["power"])
    model = c["model"]
    f = {
        "flat": lambda: x**2 * t,
        "oscillatory": lambda: t * m.sin(1 / t),
        "exp": lambda: (m.exp(t) - 1) / t,
        "cos": lambda: (m.cos(t) - 1) / t**2,
        "sin": lambda: (m.sin(t) - t) / t**3,
    }[model]()
    return x, f
