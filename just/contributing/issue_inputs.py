# /// script
# requires-python = ">=3.12"
# ///
"""Refresh compact issue measurements from local reports (never fetch sources)."""

import argparse
import base64
import hashlib
import json
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from issues import ROOT, load


def paired_suite_rows(report):
    for file, pairs in sorted(report.items()):
        if file.startswith("parsing/"):
            continue  # optional parsing backends and generated grammar are separate
        tests = []
        for name, ref in sorted(pairs.get("reference", {}).items()):
            observed = pairs.get("redirected", {}).get(name, {})
            if (
                ref["status"] == "pass"
                and ref["ms"] <= 1000
                and observed.get("status") == "failure"
                and not any(
                    tag in observed.get("detail", "")
                    for tag in ("Skipped:", "XFail:", "SkipTest:")
                )
            ):
                tests.append(
                    {
                        "name": name,
                        "failure": observed["detail"],
                        "reference_ms": ref["ms"],
                    }
                )
        design = {
            "matrices/tests/test_domains.py": "What private `_rep` domain surface and equality guarantee should DenseRep expose? Keep the public conversions separate.",
            "printing/tests/test_smtlib.py": "What extension hook should custom Boolean binder subclasses use to register symbols and scoped sorts?",
        }.get(file)
        for i in range(0, len(tests), 3):
            yield {
                "file": file,
                "tests": tests[i : i + 3],
                **({"design": design} if design else {}),
            }


def native_rows(report, weights, oracles):
    for target, oracle in sorted(oracles.items()):
        row = report["targets"].get(target)
        if (
            row
            and not row["op"]
            and not any(row.get(k) for k in ("out_of_scope", "deferred", "python_only"))
        ):
            yield {
                **oracle,
                "target": target,
                "group": row["group"],
                "weight": weights.get(target, 0),
            }


def checker_rows(paths):
    for path in sorted(paths):
        report = load(path)
        if (
            report.get("interrupted")
            or len(report.get("ops", {})) != 1
            or len(report.get("seeds", [])) != 1
        ):
            continue
        reasons = sorted(
            report.get("unknown_reasons", {}).items(), key=lambda r: (-r[1], r[0])
        )
        if reasons:
            reason, count = reasons[0]
            yield {
                "op": next(iter(report["ops"])),
                "reason": reason,
                "count": count,
                "cases": report["cases_run"],
                "seed": report["seeds"][0],
            }


def parity_rows(note):
    observations = {}
    for paragraph in note.split("\n- ")[1:]:
        summary = " ".join(paragraph.split())
        names, separator, observation = summary.partition(":")
        if not separator:
            continue
        for name in names.split("`")[1::2]:
            observations[name] = observation.strip()
    for line in note.splitlines():
        if line.startswith("case\t"):
            _, op, args = line.split("\t", 2)
            yield {
                "op": op,
                "case": line,
                "args": args,
                "observation": observations.get(
                    op, "The unseeded adapter outcomes diverged."
                ),
            }


def rubi_rows(report, cache):
    from just.rubi.rubi_parse import emit_tests

    count = 0
    with TemporaryDirectory() as tmp:
        fixture = Path(tmp) / "section.m"
        for section, row in report["prior"].items():
            size = row["processed"]
            if size <= row["solved"] or any(
                row[k] for k in ("wrong", "unverified", "timeouts")
            ):
                continue
            if not emit_tests(cache, [section + " "], fixture):
                continue
            # Hash the canonical fixture bytes (Windows writes CRLF by default).
            data = fixture.read_text(encoding="utf-8")
            digest = hashlib.sha256(data.encode("utf-8")).hexdigest()
            if digest != row["tests_sha256"]:
                continue
            lines = [line for line in data.splitlines() if line.startswith("List[")]
            bits = base64.b64decode(row["positive_bits"], validate=True)
            if (
                len(lines) != size
                or len(bits) != (size + 7) // 8
                or sum(b.bit_count() for b in bits) != row["solved"]
            ):
                raise ValueError(f"malformed Rubi floor for {section}")
            i = next(i for i in range(size) if not (bits[i // 8] >> (i % 8) & 1))
            yield {
                "section": section,
                "index": i,
                "case": lines[i],
                "verified": row["solved"],
                "processed": size,
                "tests_sha256": digest,
                "positive_bits": row["positive_bits"],
            }
            count += 1
            if count == 8:
                return


def ode_rows(report, problems):
    by_id = {r["id"]: r for r in problems}
    seen = set()
    for line in report:
        r = json.loads(line)
        group, row = r["class"], by_id.get(r["id"])
        if (
            r["engine"] != "sympy_bela"
            or r["status"] != "unevaluated"
            or group in seen
            or not row
            or row["source_sha256"] != r["source_sha256"]
            or not row["source"].rstrip().endswith("dsolve(ode,func=y(x),ics=ics)")
            or len(row["source"]) > 410
        ):
            continue
        seen.add(group)
        yield {"id": r["id"], "group": group, "source": row["source"]}
        if len(seen) == 8:
            return


def simplify_rows(report, corpus):
    if corpus["split"] != "dev":
        raise ValueError("only development cases may seed drafts")
    rows = {r["id"]: r for r in corpus["cases"]}
    seen = set()
    for r in report["engines"]["Native"]["cases"]:
        if (
            r["status"] == "pass"
            and r["target_size"] < r["result_size"]
            and r["category"] not in seen
            and r["id"] in rows
        ):
            seen.add(r["category"])
            yield {
                **rows[r["id"]],
                "result_size": r["result_size"],
                "target_size": r["target_size"],
            }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in (
        "suite-results",
        "native-coverage",
        "native-oracles",
        "checker-dir",
        "parity-note",
        "rubi-report",
        "rubi-cache",
        "ode-results",
        "ode-problems",
        "simplify-report",
        "simplify-dev",
    ):
        parser.add_argument("--" + name, type=Path)
    parser.add_argument("--probe-suite", type=int, metavar="MAX_PER_MODULE")
    parser.add_argument("--base", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    a = parser.parse_args()
    sys.path[:0] = [str(ROOT), str(ROOT / "just"), str(ROOT / "bench")]
    data = load(a.base) if a.base else {}
    if a.probe_suite is not None:
        from issue_suite import probe

        if not 0 <= a.probe_suite <= 50:
            parser.error("per-module limit must be 0 (all eligible) or 1..50")
        data["sympy"] = list(paired_suite_rows(probe(a.probe_suite)))
    if a.suite_results:
        data["sympy"] = list(paired_suite_rows(load(a.suite_results)))
    if bool(a.native_coverage) != bool(a.native_oracles):
        parser.error("native coverage and reviewed native oracles are both required")
    if a.native_coverage:
        weights = load(ROOT / "just/native/native_coverage_weights.json")["weights"]
        data["native"] = list(
            native_rows(load(a.native_coverage), weights, load(a.native_oracles))
        )
    if a.checker_dir:
        data["checker"] = list(checker_rows(a.checker_dir.glob("*.json")))
    if a.parity_note:
        data["parity"] = list(parity_rows(a.parity_note.read_text(encoding="utf-8")))
    if a.rubi_report and a.rubi_cache:
        data["rubi"] = list(rubi_rows(load(a.rubi_report), a.rubi_cache))
    if a.ode_results and a.ode_problems:
        with a.ode_results.open(encoding="utf-8") as f:
            data["ode"] = list(ode_rows(f, load(a.ode_problems)))
    if a.simplify_report and a.simplify_dev:
        data["simplify"] = list(
            simplify_rows(load(a.simplify_report), load(a.simplify_dev))
        )
    for one, two in (
        (a.rubi_report, a.rubi_cache),
        (a.ode_results, a.ode_problems),
        (a.simplify_report, a.simplify_dev),
    ):
        if bool(one) != bool(two):
            parser.error("Rubi, ODE, and simplification each require both source paths")
    if not data or any(not items for items in data.values()):
        parser.error(
            "one or more selected sources supplied no rows; inspect the inputs"
        )
    a.out.parent.mkdir(parents=True, exist_ok=True)
    a.out.write_text(
        json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(", ".join(f"{kind}: {len(items)}" for kind, items in sorted(data.items())))


if __name__ == "__main__":
    main()
