"""Separate whole-answer certificates from symptoms requiring domain review."""

import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path

from .ode_corpus import CACHE, digest, load
from .ode_report import has_verified_family

ROLES = ("symbolic", "numeric", "series")
REASONS = {
    "checker error": "E",
    "checker timeout": "T",
    "discrepancy not certified": "D",
    "point agreement only": "P",
    "residual only": "R",
    "unsupported or inconclusive": "U",
}


def result(row, role):
    return row.get(role, {}).get("verification_result", {})


def concern(row):
    """A discrepancy is a lead, not a verdict about the candidate's domain."""
    if not row["solve"].get("returned"):
        return None
    sym, num, jet = (result(row, role) for role in ROLES)
    if jet.get("verdict") == "wrong":
        return "formal coefficient or condition"
    if sym.get("verified_wrong"):
        return "exact condition"
    if num.get("verified_wrong"):
        return "exact point"
    if any(
        ball and ball.get("excludes_zero")
        for branch in num.get("branches", [])
        for point in branch.get("points", [])
        for ball in point.get("ball_residuals", [])
    ):
        return "ball excludes zero"
    if num.get("refuted"):
        return "non-certified discrepancy"
    return None


def outcome(row, adjudication):
    solve = row["solve"]
    if not solve.get("returned"):
        return "timeout" if solve["status"] == "timeout" else "other nonreturn"
    if adjudication == "refuted":
        return "refuted"
    if concern(row):
        return "unverified: discrepancy not certified"
    if has_verified_family(row):
        return "checked exact"
    jet = result(row, "series")
    if row["status"] == jet.get("verdict") == "checked_jet" and jet.get("certificate"):
        return "checked jet"
    if any(row.get(role, {}).get("verification") == "timeout" for role in ROLES):
        return "unverified: checker timeout"
    if any(row.get(role, {}).get("status") == "error" for role in ROLES):
        return "unverified: checker error"
    if jet.get("verdict") == "jet_residual_only" or result(row, "symbolic").get(
        "passed"
    ):
        return "unverified: residual only"
    if result(row, "numeric").get("passed"):
        return "unverified: point agreement only"
    return "unverified: unsupported or inconclusive"


def read_campaign(paths, corpus, manifest):
    common = None
    seen = set()
    for path in paths:
        meta = json.loads(path.with_suffix(".run.json").read_text(encoding="utf-8"))
        provenance = tuple(
            meta[key]
            for key in (
                "git_revision",
                "native_extensions_sha256",
                "harness_sha256",
                "timeout",
                "verify_timeout_each",
                "setup_timeout",
                "python",
            )
        )
        if (
            meta["engines"] != ["sympy_bela"]
            or meta["verified_mode"]
            or meta["corpus_manifest"] != manifest
            or not provenance[1]
            or "solve_cache" in meta
            or (common is not None and provenance != common)
        ):
            raise ValueError(f"incompatible campaign metadata: {path}")
        common = provenance
        pending = set(meta["selected_ids"])
        if not pending or len(pending) != len(meta["selected_ids"]):
            raise ValueError(f"{path}: empty or duplicate selection")
        with path.open(encoding="utf-8") as stream:
            for line in stream:
                row = json.loads(line)
                ident = row["id"]
                if ident in seen or ident not in pending or row["engine"] != "sympy_bela":
                    raise ValueError(f"duplicate or unexpected solve: {ident}")
                src = corpus[ident]
                for key in (
                    "source_sha256",
                    "suite",
                    "class",
                    "published",
                    "internal_id",
                ):
                    if row[key] != src[key]:
                        raise ValueError(f"{ident}: changed {key}")
                if row["solve"].get("error_phase") == "startup":
                    raise ValueError(f"{ident}: solver failed to start")
                if row["solve"].get("returned"):
                    roles = ("series",) if row["solve"]["formal_series"] else ROLES[:2]
                    for role in roles:
                        phase = row[role]
                        if (
                            phase.get("engine_version") != "1.14.0"
                            or phase.get("ground_types") != "flint"
                        ):
                            raise ValueError(
                                f"{ident}: {role} failed to start with pinned SymPy/FLINT"
                            )
                seen.add(ident)
                pending.remove(ident)
                yield row
        if pending:
            raise ValueError(f"{path}: missing {len(pending)} requested solves")
    if seen != corpus.keys():
        raise ValueError("campaign does not cover the complete published corpus")


def table(rows, review):
    groups = defaultdict(Counter)
    leads = set()
    for row in rows:
        ident = str(row["id"])
        if concern(row):
            leads.add(ident)
        verdict = outcome(row, review.get(ident))
        book = "Kamke" if "Kamke" in row["suite"] else "Other Abbasi books"
        for key in [
            ("All", "All classes"),
            (book, "All classes"),
            (book, row["class"]),
        ]:
            groups[key][verdict] += 1
    if leads != review.keys() or set(review.values()) - {"refuted", "unverified"}:
        raise ValueError("review must adjudicate exactly the discrepancy leads")

    def totals(counts):
        checked = counts["checked exact"] + counts["checked jet"]
        unknown = sum(n for k, n in counts.items() if k.startswith("unverified: "))
        returned = checked + unknown + counts["refuted"]
        return [
            counts.total(),
            returned,
            checked,
            counts["checked jet"],
            unknown,
            counts["refuted"],
            counts["timeout"],
            counts["other nonreturn"],
        ]

    lines = [
        "| Cohort | Equation class | Cases | Returned | Independently checked | Of which jets | Unverified | Refuted | Solve timeout | Other nonreturn | Unverified breakdown |",
        "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |",
    ]
    for (book, label), counts in sorted(groups.items()):
        label = label.replace("|", "&#124;").replace("`", "&#96;")
        breakdown = (
            ", ".join(
                f"{code} {n}"
                for reason, code in REASONS.items()
                if (n := counts[f"unverified: {reason}"])
            )
            or "—"
        )
        lines.append(
            f"| {book} | `{label}` | "
            + " | ".join(map(str, totals(counts)))
            + f" | {breakdown} |"
        )
    lines += ["", "| Code | Unverified reason | Returns |", "| --- | --- | ---: |"]
    for reason, code in REASONS.items():
        lines.append(
            f"| {code} | {reason} | {groups['All', 'All classes'][f'unverified: {reason}']} |"
        )
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", nargs="+", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument(
        "--leads", action="store_true", help="list leads from completed lines only"
    )
    mode.add_argument(
        "--review", type=Path, help="JSON mapping row IDs to reviewed dispositions"
    )
    args = parser.parse_args()
    if args.leads:
        for path in args.inputs:
            with path.open(encoding="utf-8") as stream:
                for line in stream:
                    if line.endswith("\n") and (
                        reason := concern(row := json.loads(line))
                    ):
                        print(row["id"], reason, sep="\t")
        return
    corpus = {row["id"]: row for row in load()}
    manifest = json.loads((CACHE / "manifest.json").read_text(encoding="utf-8"))
    review = json.loads(args.review.read_text(encoding="utf-8"))
    print(table(read_campaign(args.inputs, corpus, manifest), review), end="")
    print("\nRaw replay digests:\n")
    for path in args.inputs:
        print(f"- `{path.name}`: `{digest(path)}` (SHA-256)")
