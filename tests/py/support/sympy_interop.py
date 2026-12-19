"""Random expression programs built the same way in bela and SymPy
(tests/py/package/test_sympy_interop.py, tests/py/core/function/derivative/test_diff.py,
bench/compat_experiment.py)."""

import random

import sympy


def random_program(rng: random.Random, depth: int):
    """A random expression as a nested tuple, independent of library."""
    if depth == 0 or rng.random() < 0.2:
        leaves = [
            ("sym", "x"),
            ("sym", "y"),
            ("sym", "z"),
            ("int", rng.randint(-3, 3)),
            ("rat", rng.choice([1, -2, 3]), rng.choice([2, 3])),
        ]
        return rng.choice(leaves)
    op = rng.choice(
        ["add", "add", "mul", "mul", "sub", "div", "pow", "sin", "cos", "exp"]
    )
    if op in ("sin", "cos", "exp"):
        return (op, random_program(rng, depth - 1))
    if op == "pow":
        return (op, random_program(rng, depth - 1), rng.choice([2, 3, -1, -2]))
    return (op, random_program(rng, depth - 1), random_program(rng, depth - 1))


def evaluate(prog, lib):
    tag = prog[0]
    if tag == "sym":
        return lib.Symbol(prog[1])
    if tag == "int":
        return lib.Integer(prog[1])
    if tag == "rat":
        return lib.Rational(prog[1], prog[2])
    if tag in ("sin", "cos", "exp"):
        return getattr(lib, tag)(evaluate(prog[1], lib))
    a = evaluate(prog[1], lib)
    if tag == "pow":
        return a ** prog[2]
    b = evaluate(prog[2], lib)
    return {"add": a + b, "sub": a - b, "mul": a * b}[tag] if tag != "div" else a / b


POINT = {"x": 0.7, "y": -1.3, "z": 0.4}


def numeric(e) -> complex:
    x, y, z = sympy.symbols("x y z")
    v = e.subs({x: POINT["x"], y: POINT["y"], z: POINT["z"]}).evalf()
    return complex(v)


def close(a: complex, b: complex) -> bool:
    return abs(a - b) <= 1e-8 * max(1.0, abs(a), abs(b))
