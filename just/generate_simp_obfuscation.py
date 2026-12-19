# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Freeze the independent simplification corpus without importing either CAS."""

import argparse
import json
import random
from pathlib import Path

SEED = 0x53494D50
EGG = "https://github.com/egraphs-good/egg/blob/c590048817a35236ce9910e7c1e0b1fac670822c/tests/math.rs"
POINTS = [
    ["-7/4", "2/3"],
    ["-1/5", "5/4"],
    ["0", "-3/8"],
    ["1", "0"],
    ["3/2", "1"],
    ["2/7", "-1"],
    ["7/3", "-4/3"],
]


def obstruction(category, a, b, k, variant):
    """Return the pre-expansion target and one mathematically equivalent expansion."""
    u, v = f"({a}*x+{k})", f"({b}*y-{k})"
    if category == "algebra":
        if variant == 0:
            return f"({a}*x+{b})**2", f"{a * a}*x**2+{2 * a * b}*x+{b * b}"
        if variant == 1:
            return f"({a}*x+{b})*(y+{k})", f"{a}*x*y+{a * k}*x+{b}*y+{b * k}"
        return f"({a}*x-{b})*({a}*x+{b})", f"{a * a}*x**2-{b * b}"
    if category == "trig":
        if variant == 0:
            return f"sin({u}+{v})", f"sin({u})*cos({v})+cos({u})*sin({v})"
        if variant == 1:
            return f"cos({u}-{v})", f"cos({u})*cos({v})+sin({u})*sin({v})"
        return f"cos(2*{u})", f"2*cos({u})**2-1"
    if category == "hyperbolic":
        if variant == 0:
            return f"sinh({u}-{v})", f"sinh({u})*cosh({v})-cosh({u})*sinh({v})"
        if variant == 1:
            return f"cosh({u}+{v})", f"cosh({u})*cosh({v})+sinh({u})*sinh({v})"
        return f"sinh({u})", f"(exp({u})-exp(-{u}))/2"
    if category == "exp":
        if variant == 0:
            return f"exp({u}+{v})", f"exp({u})*exp({v})"
        if variant == 1:
            return f"exp({u}-{v})", f"exp({u})/exp({v})"
        return f"exp({u})", f"cosh({u})+sinh({u})"
    if category == "radical":
        d = (2, 3, 5, 6, 7, 10, 11)[(b + k) % 7]
        coefficient = ("x", "x+y", "x**2+1")[variant]
        sign = "-" if variant == 1 else "+"
        opposite = "+" if sign == "-" else "-"
        return (
            f"({coefficient})*({a}{sign}sqrt({d}))",
            f"({a * a - d})*({coefficient})/({a}{opposite}sqrt({d}))",
        )
    if category == "piecewise":
        threshold = ("0", "1", "-1")[variant]
        target = f"({a}*x+{b})**2"
        expanded = f"{a * a}*x**2+{2 * a * b}*x+{b * b}"
        # On the singleton x=k the known square reduces to its exact value;
        # use a separate strict half-line branch to exercise first-match order.
        return target, (
            f"Piecewise(({expanded}, x < {threshold}), "
            f"({(a * int(threshold) + b) ** 2}, Eq(x,{threshold})), ({target}, True))"
        )
    raise ValueError(category)


def row(key, category, source, target, expression, provenance):
    # The grammar is closed and x/y are the only free-variable names.
    import ast

    names = {
        node.id
        for node in ast.walk(ast.parse(expression, mode="eval"))
        if isinstance(node, ast.Name)
    }
    variables = sorted(names & {"x", "y"})
    points = (
        [[point["xy".index(name)] for name in variables] for point in POINTS]
        if variables
        else [[]]
    )
    return {
        "id": key,
        "category": category,
        "source": source,
        "kind": provenance,
        "expression": expression,
        "target": target,
        "variables": variables,
        "assumptions": {name: {"real": True} for name in variables},
        "points": points,
    }


def generate():
    rng = random.Random(SEED)
    rows = []
    for category in ("algebra", "trig", "hyperbolic", "exp", "radical", "piecewise"):
        seen = set()
        while len(seen) < 56:
            a, b, k = rng.randint(2, 12), rng.randint(2, 12), rng.randint(1, 7)
            variant = rng.randrange(3)
            target, expression = obstruction(category, a, b, k, variant)
            # Apply an independent affine context to both sides of the rewrite.
            scale, offset = rng.choice((-3, -1, 1, 2, 5)), rng.randint(-7, 7)
            target, expression = (
                f"{scale}*({text})+({offset})" for text in (target, expression)
            )
            if expression in seen:
                continue
            seen.add(expression)
            rows.append(
                row(
                    f"{category}-{len(seen):02}",
                    category,
                    f"synthetic:{category}:{variant}",
                    target,
                    expression,
                    "synthetic",
                )
            )
    for name, expression, target in (
        ("math_simplify_add", "x+(x+(x+x))", "4*x"),
        ("math_powers", "2**x*2**y", "2**(x+y)"),
        ("math_simplify_const", "1+(x-(2-1)*x)", "1"),
        ("math_simplify_root", "1/((1+sqrt(5))/2-(1-sqrt(5))/2)", "1/sqrt(5)"),
        ("math_simplify_factor", "(x+3)*(x+1)", "x*x+4*x+3"),
    ):
        rows.append(
            row(f"egg-{name}", "egg", f"{EGG}#{name}", target, expression, "egg")
        )
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.output.open("x", encoding="utf-8", newline="\n") as out:
        out.write(f'{{"seed": {SEED}, "cases": [\n')
        out.write(
            ",\n".join("  " + json.dumps(case, sort_keys=True) for case in generate())
        )
        out.write("\n]}\n")


if __name__ == "__main__":
    main()
