"""Synthetic rows for the checked/refuted campaign report, without a corpus fetch."""

import json

import pytest

from just.benchmarks.cas_suite.ode_checked_report import (
    concern,
    outcome,
    read_campaign,
    table,
)


def row(ident=1, **extra):
    return {
        "id": ident,
        "suite": "Kamke",
        "class": "[_linear]",
        "internal_id": ident,
        "source_sha256": str(ident),
        "published": {},
        "engine": "sympy_bela",
        "solve": {"returned": True, "formal_series": False},
        "status": "unverified",
        **extra,
    }


def check(**value):
    return {
        "verification_result": value,
        "engine_version": "1.14.0",
        "ground_types": "flint",
    }


def test_counts_and_requires_adjudication():
    case = row(
        status="numeric_only",
        numeric=check(
            passed=True,
            branches=[
                {
                    "points": [
                        {"ball_residuals": [{"excludes_zero": True}], "mismatch": True}
                    ]
                }
            ],
        ),
    )
    assert concern(case) == "ball excludes zero"
    assert outcome(case, None) == "unverified: discrepancy not certified"
    with pytest.raises(ValueError, match="exactly the discrepancy leads"):
        table([case], {})
    rows = [
        case,
        row(2, status="verified", symbolic=check(complete_family=True)),
        row(
            3,
            status="checked_jet",
            series=check(verdict="checked_jet", certificate="ordinary_recurrence"),
        ),
        row(4, solve={"status": "timeout"}),
        row(5, solve={"status": "error"}),
        row(6, symbolic=check(passed=True)),
        row(7, series={"verification": "timeout"}),
    ]
    report = table(rows, {"1": "refuted"})
    assert "| Kamke | `[_linear]` | 7 | 5 | 2 | 1 | 2 | 1 | 1 | 1 |" in report
    assert "| T | checker timeout | 1 |" in report
    assert "| R | residual only | 1 |" in report


def test_legacy_or_point_only_checks_do_not_count():
    assert outcome(row(status="verified", symbolic=check(passed=True)), None) == (
        "unverified: residual only"
    )
    assert outcome(row(numeric=check(passed=True)), None) == (
        "unverified: point agreement only"
    )
    assert outcome(row(series=check(verdict="jet_residual_only")), None) == (
        "unverified: residual only"
    )


def test_campaign_requires_complete_pinned_inputs(tmp_path):
    first = row(symbolic=check(complete_family=True), numeric=check())
    second = row(2, solve={"status": "timeout"})
    corpus = {1: first, 2: second}
    raw = tmp_path / "raw.jsonl"
    meta = raw.with_suffix(".run.json")
    manifest = {"problems_sha256": "corpus"}
    meta.write_text(
        json.dumps(
            {
                "git_revision": "revision",
                "native_extensions_sha256": {"_sympy_bela.so": "extension"},
                "harness_sha256": {"ode_worker.py": "worker"},
                "timeout": 3,
                "verify_timeout_each": 4,
                "setup_timeout": 30,
                "python": "python",
                "engines": ["sympy_bela"],
                "verified_mode": False,
                "corpus_manifest": manifest,
                "selected_ids": [1, 2],
            }
        ),
        encoding="utf-8",
    )

    def write(*rows):
        raw.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")

    write(first, second)
    assert list(read_campaign([raw], corpus, manifest)) == [first, second]
    write(first)
    with pytest.raises(ValueError, match="missing 1 requested solves"):
        list(read_campaign([raw], corpus, manifest))
    write(first, first)
    with pytest.raises(ValueError, match="duplicate"):
        list(read_campaign([raw], corpus, manifest))
    write({**first, "source_sha256": "changed"}, second)
    with pytest.raises(ValueError, match="changed source_sha256"):
        list(read_campaign([raw], corpus, manifest))
    write({**first, "numeric": {"status": "error"}}, second)
    with pytest.raises(ValueError, match="pinned SymPy/FLINT"):
        list(read_campaign([raw], corpus, manifest))
