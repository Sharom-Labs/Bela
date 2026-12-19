"""Audit complete paired ODE runs and report aggregates, never vendor inputs."""

import argparse
import hashlib
import json
import re
from collections import Counter, defaultdict
from decimal import Decimal
from fractions import Fraction
from pathlib import Path

from .ode_corpus import CACHE, EXPECTED, REPORT, SHA256, load
from .ode_runner import load_solve_cache, summarize


def audit(rows, meta):
    ids = set(meta["selected_ids"])
    assert ids == set(range(1, EXPECTED + 1)), (
        "headline report requires the complete published population"
    )
    corpus = {p["id"]: p for p in load()}
    assert json.loads((CACHE / "manifest.json").read_text()) == meta["corpus_manifest"]
    root = Path(__file__).resolve().parents[3]
    for filename, expected in meta["harness_sha256"].items():
        assert hashlib.sha256((root / filename).read_bytes()).hexdigest() == expected, (
            filename
        )
    for filename, expected in meta["native_extensions_sha256"].items():
        assert (
            hashlib.sha256((root / "python/sympy_bela" / filename).read_bytes()).hexdigest()
            == expected
        ), filename
    reused = {}
    if "solve_cache" in meta:
        reused, provenance = load_solve_cache(
            Path(meta["solve_cache"]["path"]), meta, list(corpus.values())
        )
        assert provenance == meta["solve_cache"]
        assert sum(bool(r.get("solve_reused")) for r in rows) == len(reused)
    assert len(rows) == 2 * EXPECTED
    assert {(r["id"], r["engine"]) for r in rows} == {
        (i, e) for i in ids for e in ["sympy", "sympy_bela"]
    }
    for row in rows:
        if row.get("solve_reused"):
            assert row["solve"] == reused[(row["id"], row["engine"])]
        for key in ["source_sha256", "suite", "class", "internal_id", "published"]:
            assert row[key] == corpus[row["id"]][key], (row["id"], key)
        if row["solve"].get("returned"):
            assert "series" in row or ("symbolic" in row and "numeric" in row)
        if row["status"] == "verified":
            proof = row["symbolic"]["verification_result"]
            if "complete_family" in proof:
                assert proof["complete_family"]
            else:  # Archived pre-certificate runs used two residual checks.
                assert proof["passed"]
                assert row["numeric"]["verification_result"]["passed"]
        if row["status"] == "verified_wrong":
            symbolic = row.get("symbolic", {}).get("verification_result", {})
            numeric = row.get("numeric", {}).get("verification_result", {})
            certificates = [
                c["residual"]
                for b in symbolic.get("branches", [])
                for c in b.get("ics", [])
                if c.get("verified_wrong")
            ]
            certificates += [
                c["exact_nonzero_residual"]
                for b in numeric.get("branches", [])
                for p in b.get("points", [])
                for c in p.get("exact_counterexamples", [])
            ]
            assert certificates and all(Fraction(c) != 0 for c in certificates)
        for role in ["solve", "symbolic", "numeric"]:
            part = row.get(role, {})
            if part.get("engine_file") and (
                role != "solve" or row["engine"] == "sympy"
            ):
                assert part["engine_version"] == "1.14.0"
                assert part["ground_types"] == "flint"
    summary = summarize(rows)
    for engine, count in [("Maple", 24419), ("Mathematica", 24128), ("Sympy", 17949)]:
        published = summary["all"]["published"][engine]
        assert published["observed"] == EXPECTED, published
        assert published["returned"] == count, published
    return summary


def class_tags(value):
    return sorted(set(re.findall(r"_[A-Za-z0-9_]+", value))) or ["unclassified"]


def has_verified_family(row):
    """Whole-result certificate, not a cached two-check residual verdict."""
    return (
        row.get("status") == "verified"
        and row.get("symbolic", {})
        .get("verification_result", {})
        .get("complete_family")
        is True
    )


def has_verified_branch(row):
    """Legacy per-branch residual evidence; never a completeness proof."""
    symbolic = (
        row.get("symbolic", {}).get("verification_result", {}).get("branches", [])
    )
    numeric = row.get("numeric", {}).get("verification_result", {}).get("branches", [])
    return any(a.get("passed") and b.get("passed") for a, b in zip(symbolic, numeric))


def verified_wrong(row):
    """Two-check refutation under the constructed expressions' branch semantics."""
    if row["status"] == "verified_wrong":
        return True
    symbolic = (
        row.get("symbolic", {}).get("verification_result", {}).get("branches", [])
    )
    numeric = row.get("numeric", {}).get("verification_result", {}).get("branches", [])
    return any(
        a.get("ode_zero") is False
        and b.get("refuted")
        and any(
            p.get("mismatch")
            and any(
                Decimal(e) > Decimal("1e-12") for e in p.get("confirmed_errors", [])
            )
            for p in b.get("points", [])
        )
        for a, b in zip(symbolic, numeric)
    )


def add_branch_rates(group, rows):
    for engine in ["sympy", "sympy_bela"]:
        selected = [r for r in rows if r["engine"] == engine]
        group[engine]["verified_wrong_by_both_checks"] = sum(
            verified_wrong(r) for r in selected
        )
        group[engine]["numeric_discrepancy_unadjudicated"] = sum(
            r["status"] == "numeric_mismatch" and not verified_wrong(r)
            for r in selected
        )
        group[engine]["one_branch_residual_checked"] = sum(
            has_verified_branch(r) for r in rows if r["engine"] == engine
        )
    return group


def aggregate(rows):
    return add_branch_rates(summarize(rows)["all"], rows)


def build(rows, meta):
    summary = audit(rows, meta)
    add_branch_rates(summary["all"], rows)
    for dimension in ["suite", "class"]:
        for key, group in summary[dimension].items():
            add_branch_rates(group, [r for r in rows if r[dimension] == key])
    tags = defaultdict(list)
    for row in rows:
        for tag in class_tags(row["class"]):
            tags[tag].append(row)
    tag_summary = {}
    for tag, selected in sorted(tags.items()):
        tag_summary[tag] = aggregate(selected)
    paired = defaultdict(dict)
    for row in rows:
        paired[row["id"]][row["engine"]] = row
    gaps = []
    for tag in tags:
        selected = [
            p for p in paired.values() if tag in class_tags(p["sympy"]["class"])
        ]
        if len(selected) < 20:
            continue
        a = sum(
            has_verified_family(p["sympy"]) and not has_verified_family(p["sympy_bela"])
            for p in selected
        )
        b = sum(
            has_verified_family(p["sympy_bela"]) and not has_verified_family(p["sympy"])
            for p in selected
        )
        ar = sum(
            bool(p["sympy"]["solve"].get("returned"))
            and not p["sympy_bela"]["solve"].get("returned")
            for p in selected
        )
        br = sum(
            bool(p["sympy_bela"]["solve"].get("returned"))
            and not p["sympy"]["solve"].get("returned")
            for p in selected
        )
        gaps.append(
            {
                "class": tag,
                "population": len(selected),
                "sympy_only_verified": a,
                "bela_only_verified": b,
                "net_verified_gap": a - b,
                "net_returned_gap": ar - br,
            }
        )
    gaps.sort(
        key=lambda g: (
            -abs(g["net_verified_gap"]),
            -abs(g["net_returned_gap"]),
            g["class"],
        )
    )
    suite_tags = defaultdict(lambda: defaultdict(list))
    for row in rows:
        for tag in class_tags(row["class"]):
            suite_tags[row["suite"]][tag].append(row)
    summary["suite_class_tags"] = {
        suite: {tag: aggregate(selected) for tag, selected in sorted(groups.items())}
        for suite, groups in sorted(suite_tags.items())
    }
    summary["class_tags"] = tag_summary
    summary["published_class_return_gaps"] = {
        published: published_return_gaps(tag_summary, published)
        for published in ("Maple", "Mathematica")
    }
    summary["biggest_class_gaps"] = gaps
    summary["verified_wrong_cases"] = [
        {
            "id": r["id"],
            "internal_id": r["internal_id"],
            "engine": r["engine"],
            "suite": r["suite"],
            "class": r["class"],
            "evidence": "exact_rational"
            if r["status"] == "verified_wrong"
            else "symbolic_and_80_digit_numeric",
            "also_has_residual_checked_branch": has_verified_branch(r),
        }
        for r in rows
        if verified_wrong(r)
    ]
    summary["numeric_mismatch_cases"] = [
        {"id": r["id"], "internal_id": r["internal_id"], "engine": r["engine"]}
        for r in rows
        if r["status"] == "numeric_mismatch"
    ]
    summary["error_phases"] = {
        e: dict(
            Counter(
                (
                    r["solve"].get("error_phase", "other")
                    + ": "
                    + r["solve"].get("error", "")[:160]
                )
                for r in rows
                if r["engine"] == e and r["solve"].get("status") == "error"
            )
        )
        for e in ["sympy", "sympy_bela"]
    }
    return summary


def published_return_gaps(tags, published):
    gaps = []
    for tag, group in tags.items():
        n = group["sympy_bela"]["attempted"]
        if n < 20:
            continue
        upstream = group["published"][published]["returned"]
        gaps.append(
            {
                "class": tag,
                "population": n,
                "published_returned": upstream,
                "vs_bela": upstream - group["sympy_bela"]["returned"],
                "vs_sympy": upstream - group["sympy"]["returned"],
            }
        )
    return sorted(
        gaps,
        key=lambda g: (
            -Fraction(g["vs_bela"], g["population"]),
            -g["vs_bela"],
            g["class"],
        ),
    )


def write_note(summary, meta, path, artifact):
    def rate(group, engine, key="verified"):
        r = group[engine]
        return f"{r[key]}/{r['attempted']} ({100 * r[key] / r['attempted']:.2f}%)"

    total = summary["all"]
    text = [
        "# Abbasi ODE suite: goal 4 differential-equation baseline",
        "",
        "## Scope, source and rights",
        "",
        f"All **{EXPECTED:,} published problem occurrences**, across **{len(summary['suite'])} book/collection suites**, from Nasser M. Abbasi’s [October 2025 ODE report]("
        + REPORT
        + "index.htm).",
        "This measures the ODE portion of roadmap goal 4—not PDEs, algebraic Solve/Reduce, or completeness of general/singular solution families. No engine changes were made.",
        "",
        "Unlike the integration edition, the ODE report supplies its SymPy commands inline. The fetcher downloads the published PDF once into the home-directory cache `.cache/bela/cas-suite/ode-october-2025/`, verifies its pinned SHA-256, and reads its monospaced SymPy input blocks; downloaded Python is never executed. All book occurrences and duplicates are retained. Upstream internal problem IDs repeat, so local case identity is one-based report order, with the original ID retained separately.",
        "",
        f"PDF SHA-256: `{SHA256}`. No explicit redistribution licence was found in the linked ODE index/introduction. Public access is not treated as permission to relicense Abbasi’s compilation or textbook material. The PDF, extracted inputs and supplied answers stay in the local cache; only harness code, aggregates and diagnostic row IDs are committed.",
        "",
        "## Method and verification",
        "",
        "The closed arithmetic constructor preserves exact rational divisions rather than Python float promotion. Published snippets with undeclared names (for example Dirac or omitted parameter declarations) remain explicit construction errors; no undefined function or input rewrite is silently invented. Construction failures are tabulated separately. These choices, and any generator globals absent from the published snippets, are additional caveats when comparing with Abbasi's SymPy totals.",
        "",
        "A source-side construction failure is not necessarily a missing solver algorithm: [published occurrence 23,466 / internal ID 23,563]("
        + REPORT
        + "indexsubsection24735.htm) contains the undeclared token `xDerivative` in its SymPy input, while its Maple/Mathematica inputs use ordinary multiplication and differentiation. The PDF extraction was cross-checked against that HTML listing. We retain the published snippet and label the construction failure rather than silently repairing only the open-source inputs.",
        "",
        "For numerical evaluation only, indefinite primitives use a consistent base point of 1; the original expression is always used for symbolic proof. Explicit finite integration limits are unchanged. Arbitrary integration constants absorb the primitive convention; singular integration paths remain inconclusive. Numerical work does not invoke symbolic integration merely to evaluate a primitive.",
        "",
        f"Pinned engine source: `{meta['git_revision']}`, a new branch from main. Local worktree native build, CPython interpreter `{meta['python']}`; platform: {meta['platform']}. SymPy **1.14.0**, FLINT ground types; bela **0.1.0**. Both execute the same published `dsolve` calls, including initial/boundary conditions and explicit hints where supplied. No Maple or Mathematica executable is run.",
        "",
        f"Each solve has a hard external **{meta['timeout']:g}s elapsed** watchdog. Imports, construction and serialization have separate **{meta['setup_timeout']:g}s** phase caps. Solve CPU/wall timers bracket only `dsolve`. Each returned equality/list gets **two independent fresh SymPy processes**, with **{meta['verify_timeout_each']:g}s each**, one for `checkodesol` (or `checksysodesol` for systems) and IC substitution, another for numerical substitution. Parsing the candidate is inside the verification cap. A timeout in one checker does not prevent the other check. Fresh solver/checker processes avoid cross-problem memoization; one computational child per CPU slot, elastic maximum two workers.",
        "",
        "Original ODE and candidate denominators and function values are checked for domain holes before substitution can cancel them. Singular sample points are discarded and resampled, never treated as wrong-answer evidence. Earlier raw solve events may be reused only through an audited provenance-compatible cache; every returned candidate still receives fresh symbolic and numerical checks. Prior checker outcomes are never reused.",
        "",
        "**At least one residual-checked branch** means the same branch passed both residual checks. **Verified family** requires a separate exact completeness certificate in new runs; archived runs used the weaker all-branches residual verdict. Numerical checking evaluates original ODE terms using candidate values and analytic derivatives, rather than evaluating an already-simplified zero. Parameters/points respect declared assumptions. Explicit systems are substituted jointly; implicit scalar curves use simple numerical roots and implicit differentiation. Checks use 50 digits, relative tolerance 1e-25, with mismatches above 1e-12 rechecked at 80 digits. Unresolved functions or quadratures, singularities, insufficient admissible points and timeouts remain inconclusive—not passes. These spot checks are not proofs of global domain coverage or completeness.",
        "",
        "**Verified wrong** means at least one branch is refuted both by symbolic ODE substitution and by a numerical mismatch above 1e-12 confirmed at 80 digits; exact nonzero rational ODE/IC certificates are an additional sufficient criterion and are counted separately. This is a verdict under the constructed expressions' principal-power/function semantics, not a claim that every author intended those branch conventions. A case can have both a residual-checked branch and a refuted sibling. Numerical discrepancies without an agreeing symbolic refutation remain unadjudicated. False/inconclusive `checkodesol` alone is never a wrong-answer verdict. Local raw records retain candidates, checker outputs, sample assignments and exact counterexamples. Formal power-series outputs count as returned but cannot pass numeric checks with an unresolved Order term.",
        "",
        "## Overall rates",
        "",
        "| Engine | Returned | At least one residual-checked branch | Verified family | Verified wrong / exact-certified subset | Unadjudicated numeric mismatch |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for e in ["sympy", "sympy_bela"]:
        text.append(
            f"| {e} | {rate(total, e, 'returned')} | {rate(total, e, 'one_branch_residual_checked')} | {rate(total, e)} | {total[e]['verified_wrong_by_both_checks']} / {total[e]['verified_wrong']} | {total[e]['numeric_discrepancy_unadjudicated']} |"
        )
    text += [
        "",
        "Every selected problem remains in the denominator, including parser/constructor errors, unsupported cases and timeouts. Symbolic-only, numeric-only, unverified and unevaluated statuses are reported in the committed aggregate artifact; none are silently counted as verified.",
        "",
        "## Published commercial-CAS comparison",
        "",
        "Abbasi’s [Table 2.1]("
        + REPORT
        + "indexchapter2.htm) reports **Maple 2025.1: 24,419/25,416 (96.077%)**, **Mathematica 14.3: 24,128/25,416 (94.932%)**, and **SymPy 1.14: 17,949/25,416 (70.621%)**. These counts are also independently recovered from all 25,416 published per-problem positive checkmarks (unmarked failures remain in the denominator) before generating this report.",
        "",
        "[Chapter 1]("
        + REPORT
        + "indexchapter1.htm) explicitly says **no verification is done**: a returned solution within three CPU minutes is counted as solved, excluding Maple DESol/ODSESolStruc and Mathematica DifferentialRoot placeholders. Thus these figures compare most closely with our **returned**, not our verified, column. CPU versus elapsed limits, different machines/Python versions, and different treatment of solution forms prevent interpreting rate differences as a controlled commercial-CAS ranking. Maple requests `singsol=all`; Mathematica requests `IncludeSingularSolutions->True`; completeness is checked only within the certificate fragment.",
        "",
        "## Solve rate per suite",
        "",
        "Published columns are Abbasi’s returned-answer rates, aggregated from his problem flags, not new commercial-system runs.",
        "",
        "| Suite | N | SymPy returned / ≥1 residual-checked / verified family | bela returned / ≥1 residual-checked / verified family | Maple published | Mathematica published |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for name, group in summary["suite"].items():
        n = group["sympy"]["attempted"]
        pct = lambda e, k, group=group, n=n: f"{100 * group[e][k] / n:.1f}%"
        pub = lambda e, group=group, n=n: (
            f"{100 * group['published'][e]['returned'] / n:.1f}%"
        )
        text.append(
            f"| {name.replace('|', '/')} | {n} | {pct('sympy', 'returned')} / {pct('sympy', 'one_branch_residual_checked')} / {pct('sympy', 'verified')} | {pct('sympy_bela', 'returned')} / {pct('sympy_bela', 'one_branch_residual_checked')} / {pct('sympy_bela', 'verified')} | {pub('Maple')} | {pub('Mathematica')} |"
        )
    text += [
        "",
        "## Solve rate per ODE class",
        "",
        "Classes are the published Maple CAS classification tags, not hints chosen after inspecting success. Multiple tags can apply to one ODE: these rows overlap and must not be summed. Full classification combinations, suite-by-class cross-tabs, construction errors, and all counts are retained in the artifact.",
        "",
        "| Published class tag | N | SymPy returned / ≥1 residual-checked / verified family | bela returned / ≥1 residual-checked / verified family | Published Maple / Mathematica | Wrong: SymPy / bela |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for tag, group in summary["class_tags"].items():
        n = group["sympy"]["attempted"]
        pct = lambda e, k, group=group, n=n: f"{100 * group[e][k] / n:.1f}%"
        text.append(
            f"| `{tag}` | {n} | {pct('sympy', 'returned')} / {pct('sympy', 'one_branch_residual_checked')} / {pct('sympy', 'verified')} | {pct('sympy_bela', 'returned')} / {pct('sympy_bela', 'one_branch_residual_checked')} / {pct('sympy_bela', 'verified')} | {100 * group['published']['Maple']['returned'] / n:.1f}% / {100 * group['published']['Mathematica']['returned'] / n:.1f}% | {group['sympy']['verified_wrong_by_both_checks']} / {group['sympy_bela']['verified_wrong_by_both_checks']} |"
        )
    text += [
        "",
        "## Biggest paired gaps by class",
        "",
        "Classes with at least 20 occurrences, ranked by absolute net whole-family certificate gap. Positive gaps favor SymPy; negative gaps favor bela. Returned gaps are shown separately: verification-form limitations can create a verified gap even when both engines return answers. Overlapping tags mean these gaps are not additive.",
        "",
        "| Class | N | SymPy-only verified | bela-only verified | Net verified gap | Net returned gap |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for g in summary["biggest_class_gaps"][:20]:
        text.append(
            f"| `{g['class']}` | {g['population']} | {g['sympy_only_verified']} | {g['bela_only_verified']} | {g['net_verified_gap']} | {g['net_returned_gap']} |"
        )
    text += [
        "",
        "## Biggest published return-rate gaps by class",
        "",
        "The largest published leads over bela among classes with at least 20 occurrences, sorted by percentage-point gap. All columns compare **returned answers** only; published answers did not undergo our checks. The full rankings are in the aggregate artifact.",
    ]
    for published, gaps in summary["published_class_return_gaps"].items():
        text += [
            "",
            f"### {published}",
            "",
            "| Class | N | Published minus bela (pp) | Published minus local SymPy (pp) |",
            "| --- | ---: | ---: | ---: |",
        ]
        for g in gaps[:10]:
            n = g["population"]
            text.append(
                f"| `{g['class']}` | {n} | {100 * g['vs_bela'] / n:+.1f} | {100 * g['vs_sympy'] / n:+.1f} |"
            )
    text += [
        "",
        "## Artifacts and reproduction",
        "",
        f"Committed aggregates: `{artifact}`. Raw records and provenance sidecars: `{meta['raw_path']}`. Raw record SHA-256: `{meta['raw_sha256']}`. The artifact records executable harness hashes, native extension hashes, caps, coverage audit and all suite/class totals. Raw inputs and expressions are not redistributed.",
        "",
        "```text",
        "just cas-ode-fetch",
        "just slots --build -n 2 -- uv sync --reinstall-package sympy_bela",
        f"just cas-ode --timeout {meta['timeout']:g} --verify-timeout {meta['verify_timeout_each']:g} --jobs 2 --output target/ode-suite/full.jsonl",
        "just cas-ode-report --input target/ode-suite/full.jsonl",
        "just cas-suite-test",
        "```",
        "",
        "Use `--resume` only with the identical input IDs, executable harness hashes, worker interpreter and caps. A resumed run never changes or discards earlier outcomes. Keep each worktree’s Cargo target and editable install local.",
    ]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(text) + "\n")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--input", type=Path, required=True)
    ap.add_argument(
        "--artifact", type=Path, default=Path("bench/results/ode-suite.json")
    )
    ap.add_argument(
        "--note", type=Path, default=Path("docs/notes/benchmarks/ode-suite.md")
    )
    ap.add_argument("--prefix-report", action="store_true")
    ap.add_argument("--kamke", type=Path)
    args = ap.parse_args(argv)
    if args.prefix_report:
        from .ode_sample import emit_report

        emit_report([args.input, *([args.kamke] if args.kamke else [])], args.note)
        return
    meta = json.loads(args.input.with_suffix(".run.json").read_text())
    raw = args.input.read_bytes()
    rows = [json.loads(line) for line in raw.splitlines()]
    summary = build(rows, meta)
    meta.update(raw_path=str(args.input), raw_sha256=hashlib.sha256(raw).hexdigest())
    args.artifact.parent.mkdir(parents=True, exist_ok=True)
    args.artifact.write_text(
        json.dumps({"run": meta, "summary": summary}, indent=2) + "\n"
    )
    write_note(summary, meta, args.note, args.artifact)
    print(json.dumps(summary["all"], indent=2))
