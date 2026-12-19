# /// script
# requires-python = ">=3.12"
# ///
"""Native verified-mode evidence counts and paired warm public-call timings."""

import argparse
import json
import sys
from collections import Counter
from math import ceil
from pathlib import Path
from statistics import median
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]


def cases(s):
    from simp_audit import compile_case, load_cases
    from verification.checker_corpus import factor_cases

    from just.fuzzing._fuzz_gen import build

    x = s.Symbol("x", positive=True)
    t = s.Symbol("t")
    y = s.Function("y")(t)
    for row in factor_cases(48):
        expr = build(row["desc"], s) if "desc" in row else s.sympify(row["source"])
        yield "factor", row["origin"], (expr,)
    for i in range(1, 9):
        yield "gcd", f"integers-{i}", (s.Integer(12 * i), s.Integer(18 * i))
    for expr in [
        *(x**n for n in range(9)),
        1 / x,
        1 / x**2,
        s.log(x),
        s.exp(x),
        s.sin(x),
        s.cos(x),
        s.cos(x) ** 2,
        s.exp(-x * x),
        s.gamma(x),
        1 / (1 + x * x),
        s.sqrt(1 + x * x),
        s.Abs(t),
    ]:
        yield "integrate", str(expr), (expr, x if expr != s.Abs(t) else t)
    for expr in [
        *(s.prod(t - n for n in range(i)) for i in range(1, 9)),
        t**2 - 2,
        t**2 + 1,
        (t - 1) ** 2,
        s.sin(t),
        s.log(t),
        s.exp(t) - 2,
        0 * t,
        1 + 0 * t,
    ]:
        yield "solve", str(expr), (expr, t)
    for rhs in [
        1,
        t,
        t * t,
        s.exp(t),
        s.sin(t),
        s.gamma(t),
        y,
        2 * y,
        t * y,
        1 + y,
        y * y,
        s.cos(y),
    ]:
        yield "dsolve", str(rhs), (y.diff(t) - rhs, y)
    for equation in [y.diff(t, 2) - y, y.diff(t, 2) + y, y.diff(t, 2) - t]:
        yield "dsolve", str(equation), (equation, y)
    for case in load_cases():
        expr, _ = compile_case(s, case)
        for op in ("simplify", "full_simplify"):
            yield op, case.id, (expr,)
    a, b, x = s.symbols("a b x", real=True)
    yield (
        "full_simplify",
        "symbolic-clamp",
        (s.Piecewise((a, x < a), (b, x > b), (x, True), evaluate=False),),
    )


def run_case(s, native, full_simplify, op, case, args, repeats, baseline=True):
    normal = full_simplify if op == "full_simplify" else getattr(s, op)
    expression_report = op in {"factor", "simplify"}
    verified = (
        getattr(native.Expression, op).report
        if expression_report
        else getattr(native, op)
    )

    def measure(run, **kwargs):
        started = perf_counter_ns()
        try:
            value = run(*args, **kwargs)
        except Exception as error:
            value = error
        return perf_counter_ns() - started, value

    base, extra, observed = [], [], []
    options = {"minimum_evidence": "unsupported"}
    if baseline:
        measure(normal)
    measure(verified, **options)
    for i in range(repeats):
        if not baseline:
            v, report = measure(verified, **options)
        elif i % 2:
            v, report = measure(verified, **options)
            b, _ = measure(normal)
        else:
            b, _ = measure(normal)
            v, report = measure(verified, **options)
        if baseline:
            base.append(b)
        extra.append(v)
        if isinstance(report, native.VerificationError):
            observed.append((report.evidence, report.evidence_detail["method"]))
        elif (
            op == "factor"
            and isinstance(report, RuntimeError)
            and str(report) == "native polynomial budget exhausted"
        ):
            return {
                "operation": op,
                "case": case,
                "evidence": None,
                "detail": str(report),
                "budget_exhausted": True,
            }
        elif isinstance(report, Exception):
            raise report
        elif expression_report:
            evidence = report.evidence
            observed.append((evidence.level, evidence.method))
        else:
            observed.append((report["evidence"], report["evidence_detail"]["method"]))
    level, detail = observed[-1]
    return dict(
        operation=op,
        case=case,
        evidence=level,
        detail=detail,
        observed_levels=sorted({v for v, _ in observed}),
        base_ns=median(base) if baseline else None,
        verified_ns=median(extra),
    )


def case_worker(channel, _engine, options):
    repeats, ops = options
    import sympy_bela as native
    import sympy_bela.sympy as s
    from sympy_bela import full_simplify

    corpus = [c for c in cases(s) if not ops or c[0] in ops]
    with channel:
        channel.send(None)

        channel.send([(op, case) for op, case, _ in corpus])
        for index, baseline in iter(channel.recv, None):
            try:
                row = run_case(
                    s, native, full_simplify, *corpus[index], repeats, baseline
                )
            except Exception as exc:
                row = {"fatal": f"{type(exc).__name__}: {exc}"}
            channel.send(row)


def measured_cases(repeats, timeout, ops=()):
    from queue import Empty

    from simp_audit import CaseDeadline, worker

    index, manifest = 0, None
    baseline = True
    while manifest is None or index < len(manifest):
        try:
            with worker("verified-mode", (repeats, ops), case_worker) as (
                channel,
                replies,
            ):
                current = replies.get(timeout=60)
                if not isinstance(current, list) or (
                    manifest is not None and current != manifest
                ):
                    raise RuntimeError("invalid or unstable case manifest")
                manifest = current
                while index < len(manifest):
                    channel.send((index, baseline))
                    try:
                        row = replies.get(timeout=timeout)
                    except Empty as exc:
                        raise CaseDeadline from exc
                    if not isinstance(row, dict) or "fatal" in row:
                        raise RuntimeError(f"{manifest[index]}: {row}")
                    yield row
                    index += 1
                    baseline = True
                channel.send(None)
        except CaseDeadline:
            if baseline:
                baseline = False
                continue
            baseline = True
            op, case = manifest[index]
            yield dict(
                operation=op,
                case=case,
                evidence=None,
                detail=f"case exceeded {timeout:g} s",
            )
            index += 1


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--repeats", type=int, default=3)
    p.add_argument(
        "--timeout", type=float, default=10, help="seconds for a paired case"
    )
    p.add_argument("--json", type=Path)
    p.add_argument("--ops", nargs="+", help="limit to named operations")
    a = p.parse_args()
    if a.repeats < 1 or not 0 < a.timeout < float("inf"):
        p.error("--repeats and finite --timeout must be positive")
    rows = list(measured_cases(a.repeats, a.timeout, a.ops))

    summary = {}
    for op in dict.fromkeys(r["operation"] for r in rows):
        group = [r for r in rows if r["operation"] == op]
        counts = Counter(r["evidence"] for r in group if r["evidence"] is not None)
        budget_exhausted = sum(r.get("budget_exhausted", False) for r in group)
        timeouts = sum(r["evidence"] is None for r in group) - budget_exhausted
        pairs = [r for r in group if r.get("base_ns") is not None]
        unpaired = len(group) - len(pairs)
        base = sum(r["base_ns"] for r in pairs) / 1e6
        verified = sum(r["verified_ns"] for r in pairs) / 1e6
        summary[op] = dict(
            counts=counts,
            timeouts=timeouts,
            unpaired=unpaired,
            base_ms=base,
            verified_ms=verified,
            delta_ms=verified - base,
        )
        if budget_exhausted:
            summary[op]["budget_exhausted"] = budget_exhausted
        deltas = sorted((r["verified_ns"] - r["base_ns"]) / 1000 for r in pairs)
        if deltas:
            summary[op].update(
                median_delta_us=median(deltas),
                p95_delta_us=deltas[ceil(0.95 * len(deltas)) - 1],
            )
        print(
            op,
            len(group),
            *(
                counts[k]
                for k in ("proved", "checked", "inconclusive", "unsupported", "failed")
            ),
            timeouts,
            unpaired,
            f"{base:.3f} {verified:.3f} {verified - base:+.3f}",
            *([f"budget_exhausted={budget_exhausted}"] if budget_exhausted else []),
            flush=True,
        )
    if a.json:
        a.json.write_text(
            json.dumps(
                dict(
                    repeats=a.repeats, timeout_s=a.timeout, summary=summary, rows=rows
                ),
                indent=2,
            )
            + "\n"
        )


if __name__ == "__main__":
    main()
