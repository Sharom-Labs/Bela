"""Deterministic, serializable hunt-hard-15 inputs and construction math."""

from itertools import product
from random import Random


def generate():
    rng = Random(1515)
    for i in range(48):
        a = sorted(rng.sample(range(-6, 7), 2 + i % 2))
        b = sorted(rng.sample(range(-6, 7), 2))
        c, d = rng.sample(range(-6, 7), 2)
        model = ("grid", "graph", "inconsistent", "multiple")[i % 4]
        p = {"a": a, "b": b, "c": c, "d": d, "model": model}
        for order in ("lex", "grlex", "grevlex"):
            yield dict(op="groebner", order=order, **p)
        yield dict(op="solve_poly_system", **p)
    for i in range(64):
        theta = rng.choice([k for k in range(-39, 40) if k % 10 != 0])
        yield {"op": "is", "model": "sin", "args": [theta, 10], "fact": "positive"}
        yield {"op": "ask", "model": "cos", "args": [theta, 10], "fact": "negative"}
        x, y = rng.choices(range(-8, 9), k=2)
        yield {
            "op": ("ask" if i % 2 else "is"),
            "model": "power",
            "args": [x, y, 1 + i % 6],
            "fact": ("real", "zero", "positive", "negative")[i % 4],
        }
    for sign, shape in product((-1, 1), ("sqrt", "abs", "sign", "arg")):
        yield {"op": "refine", "model": shape, "args": [sign]}
    for k in range(1, 73):
        nums = rng.sample(range(-8, 9), 4)
        roots = list(range(2, 2 + k % 3 + 1))
        yield {
            "op": "radsimp",
            "nums": nums[: len(roots) + 1],
            "roots": roots,
            "power": 1 + k % 3,
            "symbolic": bool(k % 2),
        }
        yield {
            "op": "nsimplify",
            "model": "dyadic",
            "nums": nums,
            "digits": 3 + k,
            "imaginary": bool(k % 2),
        }
    for k in range(8, 24):
        yield {
            "op": "nsimplify",
            "model": "thirds",
            "nums": [k],
            "digits": 8,
            "imaginary": bool(k % 2),
        }
    for k in (40, 42, 100, 102):
        for value in (-1, 1):
            for imaginary in (False, True):
                yield {
                    "op": "nsimplify",
                    "model": "tiny",
                    "nums": [value],
                    "digits": k,
                    "imaginary": imaginary,
                }


def polynomial_data(m, case):
    x, y = m.symbols("x y")
    a, b, c, d, model = (case[k] for k in ("a", "b", "c", "d", "model"))
    L = x + c * y + d
    f = m.prod(L - i for i in a)
    g = m.prod(y - j for j in b)
    if model == "graph":
        curve = c * y**2 + d * y
        return (x, y), [x - curve, g], {(c * j * j + d * j, j) for j in b}
    if model == "inconsistent":
        return (x, y), [f, f + y - b[0], g + 1], set()
    points = {(i - c * j - d, j) for i, j in product(a, b)}
    if model == "multiple":
        return (x, y), [f**2, g, f * g], points
    # Elementary ideal-preserving generator operations.
    return (x, y), [f + (x + y) * g, g], points
