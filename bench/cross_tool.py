"""Cross-tool benchmark: build the kinematic workload, take its Jacobian, and
eliminate common subexpressions, in bela, SymPy, SymEngine and CasADi.

Each (tool, size) runs in a fresh subprocess with a timeout, so a slow tool
can't stall the others and every run starts with an empty cache. For each run
it reports the time of each step, the operation count of the CSE'd Jacobian,
and the largest relative difference from bela's Jacobian at a random point.

Operation counts use one convention for every tool's CSE output: an n-ary sum
or product counts n-1, and each power or function call counts 1, with CSE
symbols as leaves. CasADi's count is the number of non-input/output/constant
instructions in its SX function. bela also reports the FLOPs of its lowered
program, which turns `x + (-1)*y` into a subtraction and so on.

Usage:
    uv run bench/cross_tool.py [--joints 4 6 8 11] [--tools sympy_bela,sympy,...]
                               [--timeout SECONDS] [--out bench/results/cross_tool.md]
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import random
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]
import slots

from just.benchmarks.sympy_ground import GROUND_TYPES, check_ground_types, timing_env

sys.path.insert(0, str(Path(__file__).parent))

TOOLS = ["sympy_bela", "sympy-fwd", "sympy", "symengine", "casadi"]


# ---------- workers (run in a subprocess) ----------


def point(n: int) -> list[float]:
    rng = random.Random(28095)
    return [rng.uniform(0.2, 1.2) for _ in range(n)]


def count_ops(exprs, kind) -> int:
    """Tree operation count of `exprs`, memoized by object identity, where
    `kind(e)` returns ("add"|"mul"|"pow"|"func"|"leaf", args)."""
    total = 0
    stack = list(exprs)
    while stack:
        e = stack.pop()
        k, args = kind(e)
        if k == "leaf":
            continue
        total += len(args) - 1 if k in ("add", "mul") else 1
        stack.extend(args)
    return total


def sympy_kind(e):
    if e.is_Add:
        return "add", e.args
    if e.is_Mul:
        return "mul", e.args
    if e.is_Pow:
        return "pow", e.args
    if e.is_Function:
        return "func", e.args
    return "leaf", ()


def bela_kind(e):
    if e.is_Add or e.is_Mul or e.is_Pow:
        return type(e).__name__.lower(), e.args
    if e.is_Function:
        return "func", e.args
    return "leaf", ()


def cse_ops(replacements, reduced, kind) -> int:
    return count_ops([v for _, v in replacements], kind) + count_ops(
        list(reduced), kind
    )


def evaluate_cse(replacements, reduced, inputs, values) -> list[float]:
    """Evaluate a SymPy-style CSE result numerically via bela, resolving
    replacements in dependency order (they need not be listed in order)."""
    import sympy_bela.sympy as sympy_bela
    from sympy_bela._engine_tools import evaluate_floats, post_order
    from sympy_bela._sympy import from_sympy

    env = {sympy_bela.Symbol(str(x)): v for x, v in zip(inputs, values)}
    pending = []
    for sym, val in replacements:
        e = from_sympy(val)
        deps = {n for n in post_order([e]) if n.is_Symbol}
        pending.append((sympy_bela.Symbol(str(sym)), e, deps))
    while pending:
        ready = [p for p in pending if p[2] <= env.keys()]
        if not ready:
            raise ValueError("CSE replacements have a cycle or an undefined symbol")
        for sym, e, _ in ready:
            env[sym] = evaluate_floats([e], env)[0]
        pending = [p for p in pending if p[0] not in env]
    return evaluate_floats([from_sympy(r) for r in reduced], env)


def timed(f):
    t = time.perf_counter()
    r = f()
    return r, time.perf_counter() - t


def work_bela(joints):
    import sympy_bela.sympy as sympy_bela
    from sympy_bela import jacobian
    from sympy_bela._engine import Program
    from workloads import backends, kinematic_chain

    (inputs, outputs), t_build = timed(
        lambda: kinematic_chain.build(backends.sympy_bela(), joints)
    )
    jac, t_jac = timed(lambda: [d for row in jacobian(outputs, inputs) for d in row])
    prog, t_cse = timed(lambda: Program(inputs, jac))
    repl, red = sympy_bela.cse(jac)
    values = point(len(inputs))
    return {
        "build": t_build,
        "jacobian": t_jac,
        "cse": t_cse,
        "ops": cse_ops(repl, red, bela_kind),
        "program_flops": prog.flops()["total"],
        "values": prog.evaluate(values),
    }


def work_sympy(joints):
    import sympy
    from workloads import backends, kinematic_chain

    (inputs, outputs), t_build = timed(
        lambda: kinematic_chain.build(backends.sympy(), joints)
    )
    jac, t_jac = timed(lambda: list(sympy.Matrix(outputs).jacobian(inputs)))
    (repl, red), t_cse = timed(
        lambda: sympy.cse(jac, optimizations="basic", order="none")
    )
    return {
        "build": t_build,
        "jacobian": t_jac,
        "cse": t_cse,
        "ops": cse_ops(repl, red, sympy_kind),
        "values": evaluate_cse(repl, red, inputs, point(len(inputs))),
    }


def work_sympy_fwd(joints):
    """The pipeline suggested in sympy#28095: CSE first, then differentiate the
    CSE'd form with SymPy's private _forward_jacobian_cse."""
    import sympy
    from sympy.simplify._cse_diff import _forward_jacobian_cse
    from workloads import backends, kinematic_chain

    (inputs, outputs), t_build = timed(
        lambda: kinematic_chain.build(backends.sympy(), joints)
    )

    def jacobian():
        repl, red = sympy.cse(
            sympy.Matrix(outputs), optimizations="basic", order="none"
        )
        jac_repl, jac, _ = _forward_jacobian_cse(repl, red, sympy.Matrix(inputs))
        return jac_repl, list(jac[0])

    (repl, jac), t_jac = timed(jacobian)
    # A second CSE pass across the replacements and the Jacobian, as in the discussion.
    syms = [s for s, _ in repl]
    exprs = [v for _, v in repl] + jac
    fresh = sympy.numbered_symbols("y")  # the first pass already used x0, x1, ...
    (repl2, red2), t_cse = timed(
        lambda: sympy.cse(exprs, symbols=fresh, optimizations="basic", order="none")
    )
    n = len(repl)
    final_repl = repl2 + list(zip(syms, red2[:n]))
    return {
        "build": t_build,
        "jacobian": t_jac,
        "cse": t_cse,
        "ops": cse_ops(final_repl, red2[n:], sympy_kind),
        "values": evaluate_cse(final_repl, red2[n:], inputs, point(len(inputs))),
    }


def work_symengine(joints):
    import symengine as se
    from workloads import backends, kinematic_chain

    (inputs, outputs), t_build = timed(
        lambda: kinematic_chain.build(backends.symengine(), joints)
    )
    jac, t_jac = timed(
        lambda: list(se.DenseMatrix(outputs).jacobian(se.DenseMatrix(inputs)))
    )
    (repl, red), t_cse = timed(lambda: se.cse(jac))
    import sympy

    to_sp = sympy.sympify
    repl_sp = [(to_sp(a), to_sp(b)) for a, b in repl]
    red_sp = [to_sp(r) for r in red]
    return {
        "build": t_build,
        "jacobian": t_jac,
        "cse": t_cse,
        "ops": cse_ops(repl_sp, red_sp, sympy_kind),
        "values": evaluate_cse(repl_sp, red_sp, inputs, point(len(inputs))),
    }


def work_casadi(joints):
    import casadi as ca
    from workloads import backends, kinematic_chain

    (inputs, outputs), t_build = timed(
        lambda: kinematic_chain.build(backends.casadi(), joints)
    )
    x = ca.vertcat(*inputs)
    jac, t_jac = timed(lambda: ca.jacobian(ca.vertcat(*outputs), x))
    # Building the Function sorts and shares the expression graph.
    f, t_cse = timed(lambda: ca.Function("J", [x], [jac]))
    skip = {ca.OP_INPUT, ca.OP_OUTPUT, ca.OP_CONST, ca.OP_PARAMETER}
    ops = sum(1 for k in range(f.n_instructions()) if f.instruction_id(k) not in skip)
    dense = ca.densify(f(point(len(inputs))))
    # CasADi stores matrices column-major; match the row-major order used elsewhere.
    values = [
        float(dense[i, j]) for i in range(dense.size1()) for j in range(dense.size2())
    ]
    return {
        "build": t_build,
        "jacobian": t_jac,
        "cse": t_cse,
        "ops": ops,
        "values": values,
    }


WORKERS = {
    "sympy_bela": work_bela,
    "sympy": work_sympy,
    "sympy-fwd": work_sympy_fwd,
    "symengine": work_symengine,
    "casadi": work_casadi,
}


# ---------- driver ----------


def run(tool: str, joints: int, timeout: float, ground: str | None = None) -> dict:
    cmd = [sys.executable, __file__, "--worker", tool, str(joints)]
    env = timing_env(f"sympy-{ground}" if ground else tool)
    try:
        p = slots.run(
            cmd, env=env, capture_output=True, text=True, timeout=timeout, check=False
        )
    except subprocess.TimeoutExpired:
        return {"error": f"timeout ({timeout:g} s)"}
    if p.returncode != 0:
        return {"error": (p.stderr.strip().splitlines() or ["failed"])[-1]}
    return json.loads(p.stdout)


def fmt_time(s: float | None) -> str:
    if s is None:
        return "—"
    if s < 1e-3:
        return f"{s * 1e6:.0f} µs"
    if s < 1:
        return f"{s * 1e3:.1f} ms"
    return f"{s:.2f} s"


def main() -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--joints", type=int, nargs="+", default=[4, 6, 8, 11])
    ap.add_argument("--tools", default=",".join(TOOLS))
    ap.add_argument("--timeout", type=float, default=300)
    ap.add_argument(
        "--out", type=Path, default=Path(__file__).parent / "results" / "cross_tool.md"
    )
    ap.add_argument("--worker", nargs=2, help=argparse.SUPPRESS)
    args = ap.parse_args()

    if args.worker:
        tool, joints = args.worker
        if tool in ("sympy", "sympy-fwd"):
            check_ground_types(os.environ["SYMPY_GROUND_TYPES"])
        print(json.dumps(WORKERS[tool](int(joints))))
        return

    tools = args.tools.split(",")
    lines = [
        "# Cross-tool benchmark: kinematic-chain Jacobian",
        "",
        f"Generated by `bench/cross_tool.py` on {platform.platform()}, Python {platform.python_version()}.",
        f"Timeout per run: {args.timeout:g} s. Inputs = joints + 9; outputs = 3.",
        "",
        "| joints | tool | build | jacobian | cse | total | ops | max rel. diff vs sympy_bela |",
        "| --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    print("\n".join(lines[-2:]), flush=True)
    comparisons = []
    for joints in args.joints:
        reference = None
        totals = {}
        for tool, ground in (
            (name, ground)
            for name in tools
            for ground in (GROUND_TYPES if name in ("sympy", "sympy-fwd") else (None,))
        ):
            label = f"{tool}-{ground}" if ground else tool
            r = run(tool, joints, args.timeout, ground)
            if "error" in r:
                row = f"| {joints} | {label} | {r['error']} | | | | | |"
            else:
                vals = r.pop("values")
                if tool == "sympy_bela":
                    reference = vals
                diff = "—"
                if reference is not None and tool != "sympy_bela":
                    diff = f"{max(abs(a - b) / max(1.0, abs(b)) for a, b in zip(vals, reference)):.1e}"
                total = r["build"] + r["jacobian"] + r["cse"]
                ops = f"{r['ops']:,}"
                if "program_flops" in r:
                    ops += f" ({r['program_flops']:,} FLOPs lowered)"
                times = " | ".join(fmt_time(r[k]) for k in ("build", "jacobian", "cse"))
                totals[label] = total
                row = f"| {joints} | {label} | {times} | {fmt_time(total)} | {ops} | {diff} |"
            lines.append(row)
            print(row, flush=True)
        if "sympy_bela" in totals:
            for tool in ("sympy", "sympy-fwd"):
                peers = [
                    f"{tool}-{ground}"
                    for ground in GROUND_TYPES
                    if f"{tool}-{ground}" in totals
                ]
                if peers:
                    peer = min(peers, key=totals.__getitem__)
                    comparisons.append(
                        f"- {joints} joints: {totals[peer] / totals['sympy_bela']:.2f}× bela speedup versus {peer} (fastest completed {tool})."
                    )
    if comparisons:
        lines.extend(["", "### Matched speedups", "", *comparisons])
        print("\n".join(comparisons), flush=True)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"\nwrote {args.out}")


if __name__ == "__main__":
    main()
