# /// script
# requires-python = ">=3.12"
# ///
"""Run the same input in three isolated workers and save non-equivalent outcomes."""

import argparse
import ast
import json
import os
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing._fuzz_adversarial import FAMILIES, FOCUSED_FAMILIES, OPS, case
from just.fuzzing._fuzz_run import Driver

BACKENDS = ("native", "dialect", "reference")
EXACT = "proven-by-exact-check"
RENDERING_OPS = frozenset({"str", "srepr", "latex", "pretty_ascii", "pretty_unicode"})
# Exact checks for these operations certify the same value (or the same
# antiderivative/ODE family modulo constants); other exact verdicts may only
# check one property of the answer and cannot resolve a form disagreement.
VALUE_COMPLETE = frozenset(
    {
        "MatrixBase.inv",
        "MatrixBase.QRdecomposition",
        "QRdecomposition",
        "DMP.sub_ground",
        "Quaternion.exp",
        "MatrixBase.rank",
        "MatrixBase.rref",
        "rref",
        "MatrixBase.eigenvals",
        "Poly.gcd",
        "Poly.resultant",
        "integrate-definite",
        "solve",
        "dsolve",
        "diff",
        "simplify_logic",
        "to_cnf",
        "contains",
        "set_union",
        "set_intersect",
        "set_complement",
        "integrate",
        "apart",
        "cancel",
        "together",
        "trigsimp",
        "powsimp",
        "radsimp",
        "factor",
        "logcombine",
        "expand_log",
        "nsimplify",
        "roots",
    }
)


def concrete(row):
    if row["value"][0] != "ok":
        return False
    proof = row["proof"]
    return not isinstance(proof, dict) or (
        proof.get("stage") != "producer-deferred"
        and not proof.get("unknown_stages", {}).get("producer-deferred", 0)
    )


def proof_kind(row):
    proof = row["proof"]
    return proof.get("kind") if isinstance(proof, dict) else None


def compatible_assumptions(results):
    """A missing fact is an abstention, not a contradictory proposition."""
    if len(results) < 2:
        return False
    try:
        facts = [ast.literal_eval(text) for _, text in results if len(text) <= 4096]
    except (SyntaxError, ValueError):
        return False
    if len(facts) != len(results):
        return False
    if all(v is None or type(v) is bool for v in facts):
        facts = [[v] for v in facts]
    if not all(
        type(row) is list
        and len(row) == len(facts[0])
        and all(v is None or type(v) is bool for v in row)
        for row in facts
    ):
        return False
    return all(len({v for v in col if v is not None}) <= 1 for col in zip(*facts))


def _same_covariant_rendering(results):
    """Compare the trees without evaluating constructors or chart caches."""

    class DefaultSymbolFlag(ast.NodeTransformer):
        def visit_Call(self, node):
            if (
                isinstance(node.func, ast.Name)
                and node.func.id == "Symbol"
                and len(node.args) == 1
                and isinstance(node.args[0], ast.Constant)
                and isinstance(node.args[0].value, str)
                and len(node.keywords) == 1
                and node.keywords[0].arg == "commutative"
                and isinstance(node.keywords[0].value, ast.Constant)
                and node.keywords[0].value.value is True
            ):
                node.keywords = []
            return self.generic_visit(node)

    trees = set()
    try:
        for status, text in results:
            if status != "ok" or len(text) > 16384:
                return False
            tree = DefaultSymbolFlag().visit(ast.parse(text, mode="eval"))
            trees.add(ast.dump(tree))
    except (SyntaxError, ValueError, RecursionError):
        return False
    return len(trees) == 1


def classify(op, outcomes):
    if any(proof_kind(row) == "refuted" for row in outcomes.values()):
        return "refuted"
    if op in {
        "QRdecomposition",
        "MatrixBase.QRdecomposition",
        "together",
        "eigenvals",
        "eigenvects",
        "jordan_form",
        "eq_rebuild",
        "parse",
        "subs",
        "xreplace",
        "integrate",
        "risch.laurent_series",
        "diff",
        "inv",
        "simplify",
        "expand",
    } and all(
        name in outcomes and proof_kind(outcomes[name]) == "outside-domain"
        for name in BACKENDS
    ):
        return "outside-mathematical-domain"
    available = [row for row in outcomes.values() if concrete(row)]
    results = {tuple(row["value"]) for row in available}
    if (
        op.removeprefix("@")
        in ("BaseCovarDerivativeOp.__call__", "CovarDerivativeOp.__call__")
        and len(available) == len(outcomes)
        and len(results) > 1
        and _same_covariant_rendering(results)
    ):
        return "rendering-disagreement"
    if (
        op.removeprefix("@") in ("get_known_facts", "get_number_facts")
        and len(available) == len(outcomes)
        and len(results) > 1
    ):
        from just.fuzzing._fuzz_fact_definitions import equivalent

        if equivalent(results):
            return "definition-equivalent"
    if op == "assumptions" and compatible_assumptions(results):
        return "assumptions-abstention"
    if len(available) == len(outcomes) and len(results) > 1 and op in RENDERING_OPS:
        return "rendering-disagreement"
    if (
        op == "parse_str"
        and len(results) > 1
        and len(available) == len(outcomes)
        and all(
            proof_kind(row) == EXACT
            and row["proof"].get("scope") == "closed-parser-rendering"
            for row in available
        )
    ):
        return "rendering-disagreement"
    if (
        op in ("nullspace", "eigenvals", "solve", "solveset")
        and len(results) > 1
        and len(available) == len(outcomes)
        and all(
            proof_kind(row) == EXACT
            and row["proof"].get("scope")
            == {
                "nullspace": "faithful-nullspace-rounding",
                "eigenvals": "input-precision-eigenvalue-enclosure",
                "solve": "rounded-cubic-backward-error",
                "solveset": "rounded-closed-quartic",
            }[op]
            for row in available
        )
    ):
        return "rounding-equivalent"
    if (
        op == "series"
        and len(results) > 1
        and len(available) == len(outcomes)
        and all(
            proof_kind(row) == EXACT
            and row["proof"].get("scope") == "rounded-series-germ"
            for row in available
        )
    ):
        return "rounding-equivalent"
    if (
        op.removeprefix("@") == "classify_ode"
        and len(results) > 1
        and len(available) == len(outcomes)
        and all(
            proof_kind(row) == EXACT
            and row["proof"].get("scope") == "affine-ode-hint-variation"
            for row in available
        )
    ):
        return "method-list-variation"
    if (
        op.removeprefix("@") == "solve"
        and len(results) > 1
        and len(available) == len(outcomes)
        and all(
            proof_kind(row) == EXACT
            and row["proof"].get("scope") == "same-cubic-candidate-orbit"
            for row in available
        )
    ):
        return "proved-equivalent"
    if (
        op == "free_symbols"
        and len(results) > 1
        and len(available) == len(outcomes)
        and all(
            proof_kind(row) == EXACT
            and row["proof"].get("scope") == "typed-boolean-constructor-symbols"
            for row in available
        )
    ):
        return "constructor-form-variation"
    if len(results) > 1 and not (
        all(proof_kind(row) == EXACT for row in available)
        and (
            op in VALUE_COMPLETE
            or op in ("simplify", "subs")
            and all(
                row["proof"].get("scope") == "complete-boolean-relation"
                for row in available
            )
            or op == "subs"
            and all(
                row["proof"].get("scope") == "typed-boolean-substitution"
                for row in available
            )
            or op in ("subs", "xreplace")
            and all(
                row["proof"].get("scope")
                in (
                    "regular-substitution",
                    "piecewise-substitution-on-defined-ordered-guard",
                )
                for row in available
            )
            or op == "solveset"
            and all(
                row["proof"].get("scope") == "complete-solution-set"
                for row in available
            )
            or op == "expand"
            and all(
                row["proof"].get("scope") == "regular-expansion" for row in available
            )
            or op == "limit"
            and all(
                row["proof"].get("scope") == "requested-limit-germ" for row in available
            )
            or op.removeprefix("@") in ("series", "nseries", "Expr.nseries")
            and all(
                row["proof"].get("scope") == "requested-series-germ"
                for row in available
            )
        )
    ):
        return "unresolved-value-or-form"
    if len(available) < len(outcomes):
        return (
            "unavailable"
            if len({tuple(row["value"]) for row in outcomes.values()}) == 1
            else "dispatch-disagreement"
        )
    return "same-rendering" if len(results) == 1 else "proved-equivalent"


def evaluate(drivers, c, i):
    seen = {}
    for b, driver in drivers.items():
        side = "sympy" if b == "reference" else "sympy_bela"
        row = driver.run(i, c, sides=(side,))
        seen[b] = {"value": row[side], "proof": row.get("result_check")}
    return seen


def corpus_rows(paths, seed, offset, budget, *, reviewed=False):
    from itertools import chain, islice

    from just.fuzzing._fuzz_adversarial_corpus import (
        intake,
        reviewed_corrections,
        variant,
    )

    sources = chain(reviewed_corrections() if reviewed else (), intake(paths))
    for c in islice(sources, offset, offset + budget):
        yield dict(c, grammar="historical-original")
        mut = variant(c, seed)
        if mut is not None:
            yield dict(mut, grammar="historical-mutation")


def saved_disagreements(paths, *, include_partial=False):
    """Replay exact unresolved descriptors without another round of mutation."""
    from just.fuzzing._fuzz_adversarial_corpus import latest_replay_rows

    for row in latest_replay_rows(paths):
        c = row["case"]
        op = c.get("slice", c["op"].removeprefix("@"))
        outcomes = row["backends"]
        label = classify(op, outcomes)
        partial = (
            include_partial
            and label == "refuted"
            and any(
                concrete(result)
                and proof_kind(result) not in (EXACT, "refuted", "outside-domain")
                for result in outcomes.values()
            )
        )
        if label == "unresolved-value-or-form" or partial:
            yield dict(c, raw_reference=True)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--seed", type=int, required=True)
    p.add_argument("--per-family", type=int, default=2000)
    p.add_argument("--ops", nargs="+", choices=OPS, default=OPS)
    p.add_argument(
        "--families",
        nargs="+",
        choices=(*FAMILIES, *FOCUSED_FAMILIES),
        default=FAMILIES,
    )
    p.add_argument("--timeout", type=float, default=1)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--corpus", action="append", type=Path, default=[])
    p.add_argument("--reviewed-corrections", action="store_true")
    p.add_argument(
        "--retry-unresolved",
        action="append",
        type=Path,
        default=[],
        metavar="JSONL",
        help="replay saved disagreements exactly, without mutations",
    )
    p.add_argument(
        "--include-partial",
        action="store_true",
        help="also retry refuted disagreements with an uncertified concrete result",
    )
    p.add_argument("--offset", type=int, default=0)
    p.add_argument(
        "--keep-all", action="store_true", help="retain proofs for matching outputs"
    )
    a = p.parse_args(argv)
    if a.per_family < 1 or a.offset < 0 or not 0 < a.timeout <= 10:
        p.error("invalid case budget or timeout")
    for family in a.families:
        if family in FOCUSED_FAMILIES and list(a.ops) != [FOCUSED_FAMILIES[family]]:
            p.error(f"{family} requires --ops {FOCUSED_FAMILIES[family]}")
    if a.include_partial and not a.retry_unresolved:
        p.error("--include-partial requires --retry-unresolved")
    if a.retry_unresolved and (a.corpus or a.reviewed_corrections):
        p.error("--retry-unresolved cannot be combined with corpus inputs")
    if any(
        a.out.with_suffix(".jsonl").resolve() == pth.resolve()
        for pth in a.retry_unresolved
    ):
        p.error("replay output cannot overwrite the input ledger")
    a.out.parent.mkdir(parents=True, exist_ok=True)
    totals = {}
    drivers = {
        b: Driver(a.timeout, dict(os.environ, BELA_FUZZ_BACKEND=b)) for b in BACKENDS
    }
    try:
        with a.out.with_suffix(".jsonl").open("w") as sink:
            if a.corpus or a.reviewed_corrections or a.retry_unresolved:
                if a.retry_unresolved:
                    from itertools import islice

                    inputs = islice(
                        saved_disagreements(
                            a.retry_unresolved, include_partial=a.include_partial
                        ),
                        a.offset,
                        a.offset + a.per_family,
                    )
                else:
                    inputs = corpus_rows(
                        a.corpus,
                        a.seed,
                        a.offset,
                        a.per_family,
                        reviewed=a.reviewed_corrections,
                    )
                for i, c in enumerate(inputs):
                    if c["kind"] == "table-c":
                        # Legacy C fixtures still have a callable Python operation;
                        # this campaign asks for three distinct Python interfaces.
                        c = dict(c, kind="table", original_kind="table-c")
                    op = c.get("slice", c["op"].removeprefix("@"))
                    seen = evaluate(drivers, c, i)
                    label = classify(op, seen)
                    tag = f"{op}/{c['grammar']}"
                    totals.setdefault(tag, Counter())[label] += 1
                    sink.write(
                        json.dumps({"case": c, "kind": label, "backends": seen}) + "\n"
                    )
                    sink.flush()
                a.out.write_text(
                    json.dumps(
                        {
                            "seed": a.seed,
                            "python_hash_seed": os.environ.get("PYTHONHASHSEED"),
                            "offset": a.offset,
                            "per_family": a.per_family,
                            "rows": totals,
                        },
                        indent=2,
                    )
                    + "\n"
                )
                return 0
            for family in a.families:
                for op in a.ops:
                    counts = Counter()
                    for i in range(a.offset, a.offset + a.per_family):
                        c = case(a.seed, i, op, family)
                        seen = evaluate(drivers, c, i)
                        label = classify(op, seen)
                        counts[label] += 1
                        if a.keep_all or label not in (
                            "same-rendering",
                            "proved-equivalent",
                        ):
                            sink.write(
                                json.dumps({"case": c, "kind": label, "backends": seen})
                                + "\n"
                            )
                            sink.flush()
                    totals[f"{op}/{family}"] = dict(counts)
                    a.out.write_text(
                        json.dumps(
                            {
                                "seed": a.seed,
                                "python_hash_seed": os.environ.get("PYTHONHASHSEED"),
                                "offset": a.offset,
                                "per_family": a.per_family,
                                "rows": totals,
                            },
                            indent=2,
                        )
                        + "\n"
                    )
                    print(op, family, dict(counts), flush=True)
    finally:
        for driver in drivers.values():
            driver.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
