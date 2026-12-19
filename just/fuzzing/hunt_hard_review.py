# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Measure rollback recall and shrink exact counterexamples, never replay input text from strangers."""

import argparse
import ast
import json
import queue
from collections import Counter
from dataclasses import replace
from pathlib import Path

from hunt_hard_cases import cases as hard_cases
from hunt_scale import Worker, cases, load


def signature(family, m, c):
    """Match mechanisms, not generator tags or textual fixture equality."""
    if family == "solve":
        if c.fn != "solveset":
            return None
        (f,), (x,) = c.input(m.S)
        from hunt import principal_kind

        branch = principal_kind(f, x)
        if branch is None:
            return None
        names = {"offset-log": 0, "centered-log": 1, "cube-root": 2, "two-thirds": 3}
        k = names[branch[0]]
        return f"branch-{c.real}-{k}" if k < 2 or c.real else None
    if c.op != "limit":
        return None
    f, x, z = c.input(m.S)
    if not m.unit_circle(f, x):
        return None
    phase = f.args[0].base.args[0]
    numerator, denominator = m.S.cancel(phase).as_numer_denom()
    if z == m.S.oo and m.S.degree(numerator, x) > m.S.degree(denominator, x):
        return "identity-inf"
    if z == 0 and denominator.subs(x, 0) == 0 and numerator.subs(x, 0) != 0:
        return f"identity-{c.side}"
    return None


def verdict(family, row):
    if "timeout" in row:
        return ("timeout", "timeout")
    key = "outcome" if family == "solve" else "verdict"
    return tuple(row[m][key] for m in ("sympy_bela", "sympy"))


def controls(family, m):
    if family == "solve":
        for c in m.targets():
            if c.id in {
                f"branch-{real}-{k}"
                for real in (False, True)
                for k in range(4 if real else 2)
            }:
                yield c
    else:
        yield from (c for c in m.corpus(877) if c.id.startswith("identity-"))


def replay(worker, c):
    return worker.run(c, 2)


def reductions(text):
    """Replace one expression node at a time by a child or small literal."""
    tree = ast.parse(text, mode="eval")
    for node in ast.walk(tree):
        if not isinstance(node, (ast.BinOp, ast.UnaryOp, ast.Constant, ast.Call)):
            continue
        old = ast.get_source_segment(text, node)
        if not old:
            continue
        proposals = [ast.Constant(i) for i in (0, 1, -1)]
        if isinstance(node, (ast.BinOp, ast.UnaryOp)):
            proposals.extend(
                x for x in ast.iter_child_nodes(node) if isinstance(x, ast.expr)
            )
        if isinstance(node, ast.Call):
            proposals.extend(a for a in node.args if not isinstance(a, ast.Tuple))
        # Replacing exact AST nodes rather than text occurrences preserves precedence.
        for proposal in proposals:

            class Mutate(ast.NodeTransformer):
                def visit(self, item, node=node, proposal=proposal):
                    if isinstance(item, ast.expr) and (
                        item.lineno,
                        item.col_offset,
                        item.end_lineno,
                        item.end_col_offset,
                    ) == (
                        node.lineno,
                        node.col_offset,
                        node.end_lineno,
                        node.end_col_offset,
                    ):
                        return proposal
                    return super().visit(item)

            candidate = ast.unparse(Mutate().visit(ast.parse(text, mode="eval")))
            if (len(candidate), candidate) < (len(text), text):
                yield candidate


def shrink(family, m, c, row, *, budget=32):
    """Greedy bounded reduction; retain the same oracle verdict and bug class."""
    desired = verdict(family, row)
    mechanism = signature(family, m, c)
    field = "eq" if family == "solve" else "f"
    candidate = getattr(c, field)
    if not isinstance(candidate, str):
        return c, row, 0
    worker = None
    attempts = 0
    seen = {candidate}
    try:
        while attempts < budget:
            for shorter in dict.fromkeys(reductions(candidate)):
                if shorter in seen:
                    continue
                seen.add(shorter)
                attempts += 1
                alt = replace(c, **{field: shorter})
                try:
                    same = signature(family, m, alt) == mechanism
                    if same:
                        if worker is None:
                            worker = Worker(family)
                        result = replay(worker, alt)
                        if verdict(family, result) == desired:
                            c, candidate, row = alt, shorter, result
                            break
                except (queue.Empty, EOFError, BrokenPipeError):
                    worker.close()
                    worker = None
                except (TypeError, AttributeError, ValueError, SyntaxError):
                    pass
                if attempts >= budget:
                    return c, row, attempts
            else:
                break
    finally:
        if worker is not None:
            worker.close()
    return c, row, attempts


def main():
    p = argparse.ArgumentParser()
    p.add_argument("family", choices=("solve", "limit"))
    p.add_argument("action", choices=("controls", "recall", "shrink"))
    p.add_argument("input", type=Path, nargs="?")
    p.add_argument("--seed", type=int, default=1843)
    p.add_argument("--size", type=int, default=5000)
    p.add_argument("--hard", action="store_true")
    p.add_argument(
        "--fixed-input",
        type=Path,
        help="require the identical case to pass on fixed bela",
    )
    p.add_argument("--expected", choices=("checked", "wrong"), default="wrong")
    p.add_argument("--case", help="case ID to shrink; default: first hit per mechanism")
    a = p.parse_args()
    m = load(a.family)
    known = list(controls(a.family, m))
    for c in known:
        if signature(a.family, m, c) != c.id:
            raise RuntimeError(f"invalid historical signature: {c}")
    if a.action == "controls":
        w = Worker(a.family)
        try:
            for c in known:
                row = replay(w, c)
                print(json.dumps(row), flush=True)
                if verdict(a.family, row) != (a.expected, "wrong"):
                    raise RuntimeError(f"failed historical control: {row}")
        finally:
            w.close()
        return

    generated = (
        hard_cases(m, a.family, a.seed, a.size, cases)
        if a.hard
        else cases(m, a.family, a.seed, a.size)
    )
    controls_by_id = {c.id: c for c in known}
    hits = Counter(dict.fromkeys(controls_by_id, 0))
    variant_hits = hits.copy()
    first = {}
    rows = (json.loads(line) for line in a.input.read_text().splitlines())
    fixed = (
        iter(json.loads(line) for line in a.fixed_input.read_text().splitlines())
        if a.fixed_input
        else None
    )
    for c, row in zip(generated, rows, strict=True):
        if c.id != row.get("id", row.get("case")):
            raise RuntimeError(f"generated case does not match replay row: {c.id}")
        label = signature(a.family, m, c)
        v = verdict(a.family, row)
        repaired = True
        if fixed is not None:
            same_input = next(fixed)
            if same_input.get("id", same_input.get("case")) != c.id or same_input.get(
                "descriptor"
            ) != row.get("descriptor"):
                raise RuntimeError(f"fixed replay input mismatch: {c.id}")
            repaired = verdict(a.family, same_input)[0] == "checked"
        if label is not None and v[0] == "wrong" and repaired:
            hits[label] += 1
            control = controls_by_id[label]
            # A different descriptor spelling is not a different expression.
            if c.input(m.S) != control.input(m.S):
                variant_hits[label] += 1
                if variant_hits[label] == 1:
                    first[label] = c, row
            elif label not in first:
                first[label] = c, row
        if a.case == c.id:
            first = {c.id: (c, row)}
            break
    if a.action == "recall":
        if fixed is not None and next(fixed, None) is not None:
            raise RuntimeError("fixed replay has extra rows")
        print(
            json.dumps(
                {
                    "rediscovered": sum(v > 0 for v in hits.values()),
                    "historical": len(hits),
                    "hits": hits,
                    "variant_hits": variant_hits,
                },
                sort_keys=True,
            )
        )
    elif not first:
        raise RuntimeError("no counterexamples selected")
    else:
        for label, (c, row) in first.items():
            reduced, result, attempts = shrink(a.family, m, c, row)
            print(
                json.dumps(
                    {
                        "mechanism": label,
                        "original": row,
                        "shrunk": result,
                        "attempts": attempts,
                        "expression": getattr(
                            reduced, "eq" if a.family == "solve" else "f"
                        ),
                    }
                )
            )


if __name__ == "__main__":
    main()
