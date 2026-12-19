"""Original benchmark fixtures; no imported problem corpus. Regenerate with -m bench.agent.corpus."""

import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROVENANCE = {"source": "original:bench/agent/corpus.py", "license": "MIT"}


def tasks(split):
    if split not in {"public", "held-out"}:
        raise ValueError("unknown split")
    for n in [2] if split == "public" else range(3, 9):
        for area, family, level, prompt, op, args, check, ref in instances(n):
            yield {
                "id": f"{split}/{area}/{family}/{n}",
                "area": area,
                "family": family,
                "difficulty": level,
                "provenance": PROVENANCE,
                "prompt": prompt,
                "tool_example": {"op": op, "args": args},
                "acceptance": {"check": check, "reference": ref},
            }


def instances(n):
    p = n + 1
    # Integration: endpoint primitives calculated by hand, not by an integrator.
    for family, f, lo, hi, value, level in [
        (
            "polynomial",
            f"{n}*x**3 - {p}*x + 1",
            -1,
            n,
            f"{n}*({n}**4-1)/4-{p}*({n}**2-1)/2+{p}",
            "basic",
        ),
        ("reversed", f"(x-{n})**4", p, 0, f"-(1+{n}**5)/5", "intermediate"),
        (
            "exponential",
            f"x*exp({n}*x)",
            0,
            1,
            f"(({n}-1)*exp({n})+1)/{n}**2",
            "intermediate",
        ),
    ]:
        yield (
            "integration",
            family,
            level,
            f"Compute the oriented definite integral of {f} in x from {lo} to {hi}. Return an exact expression string.",
            "integrate",
            {"expr": f, "lower": lo, "upper": hi},
            "scalar",
            value,
        )

    # Filtered real roots; the finite reference sets follow from factorization.
    for family, f, condition, bounds, roots in [
        (
            "positive",
            f"(x+{n})*(x-{n})*(x-{p})",
            "x > 0",
            {"lower": 0, "lower_closed": False},
            [n, p],
        ),
        (
            "interval",
            f"(x+{n})*x*(x-{n})*(x-{p})",
            f"-{n} <= x < {n}",
            {"lower": -n, "lower_closed": True, "upper": n},
            [-n, 0],
        ),
        (
            "excluded-pole",
            f"(x-{n})*(x-{p})*(x+{n})/(x-{n})",
            f"x != {n}",
            {"exclude": [n]},
            [-n, p],
        ),
    ]:
        yield (
            "conditional-solving",
            family,
            "intermediate",
            f"Find all distinct real roots of {f} = 0 subject to {condition}. Respect the domain of the original expression. Return a JSON list of exact expression strings; order does not matter.",
            "solve",
            dict(expr=f, **bounds),
            "roots",
            list(map(str, roots)),
        )

    for family, f, domain, poly in [
        ("cancel", f"(x**2-{n * n})/(x-{n})", f"x != {n}", f"x+{n}"),
        ("binomial", f"(x+{n})**2-(x-{n})**2", "all real x", f"{4 * n}*x"),
        ("higher-pole", f"(x**3-{n**3})/(x-{n}) - x**2", f"x != {n}", f"{n}*x+{n * n}"),
    ]:
        yield (
            "simplification",
            family,
            "basic" if family == "binomial" else "intermediate",
            f"Simplify {f} on its stated domain ({domain}). Return only the equivalent polynomial of degree at most one as an exact expression string; no extra exclusions or nonconstant denominators.",
            "simplify",
            {"expr": f},
            "polynomial",
            poly,
        )

    for family, expr, point, direction, answer in [
        ("removable", f"(exp({n}*x)-1)/x", 0, "+", str(n)),
        ("left-pole", f"(x+{p})/(x-{n})", n, "-", "-oo"),
    ]:
        yield (
            "limits-series",
            family,
            "intermediate",
            f"Find the real limit of {expr} as x approaches {point} from the {'right' if direction == '+' else 'left'}. Return an exact expression string (oo or -oo for signed infinity).",
            "limit",
            {"expr": expr, "point": point, "direction": direction},
            "scalar",
            answer,
        )
    yield (
        "limits-series",
        "shifted-jet",
        "advanced",
        f"Give the first four Taylor coefficients of 1/(1+{n}*(x-{p})) about x={p}. Return four exact expression strings in increasing powers of (x-{p}), including zeros if any.",
        "series",
        {"expr": f"1/(1+{n}*(x-{p}))", "point": p, "order": 4},
        "coefficients",
        [str((-n) ** i) for i in range(4)],
    )

    matrix = [[n, 1, 0], [1, p, 1], [0, 1, 2]]
    yield (
        "linear-algebra",
        "determinant",
        "basic",
        f"Compute the exact determinant of the row-major matrix {matrix}. Return an exact expression string.",
        "det",
        {"matrix": matrix},
        "scalar",
        str(n * (2 * p - 1) - 2),
    )
    matrix = [[n, 1], [2, p]]
    det = n * p - 2
    yield (
        "linear-algebra",
        "inverse",
        "intermediate",
        f"Compute the exact inverse of {matrix}. Return a row-major JSON 2x2 array of exact expression strings.",
        "inv",
        {"matrix": matrix},
        "matrix",
        [[f"{p}/{det}", f"-1/{det}"], [f"-2/{det}", f"{n}/{det}"]],
    )
    matrix = [[n, 1, 2], [0, n, 1], [0, 0, p]]
    yield (
        "linear-algebra",
        "spectrum",
        "intermediate",
        f"List the eigenvalues of {matrix}, including algebraic multiplicities by repetition. Return a JSON list of exact expression strings in any order.",
        "eigenvals",
        {"matrix": matrix},
        "multiset",
        [str(n), str(n), str(p)],
    )

    for family, a, b, y0, solution in [
        ("forcing", "0", f"{n}*x+{p}", 2, f"2+{n}*x**2/2+{p}*x"),
        ("growth", str(-n), "0", p, f"{p}*exp({n}*x)"),
        ("relaxation", str(n), str(n * p), p + 2, f"{p}+2*exp(-{n}*x)"),
    ]:
        yield (
            "odes",
            family,
            "intermediate" if family != "forcing" else "basic",
            f"Solve y'(x) + ({a})*y(x) = {b}, y(0)={y0}, for all real x. Return only y(x) as an exact expression string with no arbitrary constants.",
            "ode",
            {"a": a, "b": b, "y0": y0},
            "ivp",
            solution,
        )

    for family, f, jac in [
        (
            "coupled",
            [f"{n}*x*y + y**2", f"x**3-{p}*y"],
            [[f"{n}*y", f"{n}*x+2*y"], ["3*x**2", str(-p)]],
        ),
        ("chain", [f"(x+{n}*y)**3"], [[f"3*(x+{n}*y)**2", f"{3 * n}*(x+{n}*y)**2"]]),
        (
            "rectangular",
            [f"x*y*z+{n}*z", f"{p}*x**2-y*z"],
            [["y*z", "x*z", f"x*y+{n}"], [f"{2 * p}*x", "-z", "-y"]],
        ),
    ]:
        variables = ["x", "y", "z"] if family == "rectangular" else ["x", "y"]
        yield (
            "jacobian-codegen",
            family,
            "advanced",
            f"For F={f}, generate Python source as a JSON string defining jacobian({', '.join(variables)}). Return the row-major Jacobian (one row per output, one column per argument). Use straight-line single assignments and a final return of nested lists/tuples; integer literals, +, -, *, and literal nonnegative integer powers only. No imports, calls, or division. Must work exactly for arbitrary integer inputs.",
            "jacobian",
            {"exprs": f, "variables": variables},
            "code",
            jac,
        )

    for family, value, src, dst, answer in [
        ("speed", 9 * n, "km/h", "m/s", f"{5 * n}/2"),
        ("area", n * p, "cm**2", "m**2", f"{n * p}/10000"),
        ("temperature", 18 * n + 32, "degF", "degC", str(10 * n)),
    ]:
        yield (
            "units",
            family,
            "intermediate" if family == "temperature" else "basic",
            f"Convert the exact {'absolute temperature' if family == 'temperature' else 'quantity'} {value} {src} to {dst}. Return a JSON object with an exact expression string 'value' and unit label '{dst}' in 'unit'.",
            "convert",
            {"value": value, "source": src, "target": dst},
            "quantity",
            {"value": answer, "unit": dst},
        )


def encoded(split):
    return "".join(
        json.dumps(row, sort_keys=True) + "\n" for row in tasks(split)
    ).encode()


def manifest():
    return {
        split: {
            "sha256": hashlib.sha256(encoded(split)).hexdigest(),
            "count": sum(1 for _ in tasks(split)),
        }
        for split in ("public", "held-out")
    }


if __name__ == "__main__":
    for name in ("public", "held-out"):
        (HERE / f"{name}.jsonl").write_bytes(encoded(name))
    (HERE / "splits.json").write_text(
        json.dumps(manifest(), indent=2) + "\n", encoding="utf-8"
    )
