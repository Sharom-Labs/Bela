# /// script
# requires-python = ">=3.12"
# ///
"""Pin and reconcile the original common-interface migration cohort.

Run `just native-milestone --init` once after a fresh native-audit, then
`just native-milestone` at cluster checkpoints. Registration is not verification.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import hashlib
import json
from collections import Counter

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs/audits/common-interface/to-5000"
RAW = ROOT / "target/common-interface-audit/native.json"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cohort_hash(names):
    return hashlib.sha256("\n".join(sorted(names)).encode()).hexdigest()


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )


def initialize(out=OUT, raw=RAW, root=ROOT):
    if (out / "baseline.json").exists():
        raise ValueError("baseline already exists; do not replace the original cohort")
    data = read(raw)
    if data["errors"] or data["versions"]["sympy"] != "1.14.0":
        raise ValueError("baseline requires a clean pinned SymPy 1.14.0 probe")
    eligible = {k: v for k, v in data["targets"].items() if not v.get("python_only")}
    covered = sum(bool(t["op"]) for t in eligible.values())
    if len(eligible) != 6925 or covered != 1833:
        raise ValueError(
            "recover the original 6925/1833 cohort; do not silently rebase"
        )
    snapshot = root / "docs/audits/common-interface/snapshot.json"
    audit = read(snapshot)
    if not audit["this_invocation_rebuilt"]:
        raise ValueError("initialize from a freshly rebuilt audit")
    write(out / "baseline-probe.json", data)
    write(out / "baseline-audit.json", audit)
    write(
        out / "baseline.json",
        {
            "versions": data["versions"],
            "eligible": len(eligible),
            "registered": covered,
            "milestone": 5000,
            "eligible_sha256": cohort_hash(eligible),
            "probe_sha256": digest(out / "baseline-probe.json"),
            "audit_sha256": digest(out / "baseline-audit.json"),
            "origin": "Fresh rebuilt audit before any to-5000 operation migrations",
        },
    )


def reconcile(out=OUT, raw=RAW, root=ROOT):
    base = read(out / "baseline.json")
    old = read(out / "baseline-probe.json")
    if digest(out / "baseline-probe.json") != base["probe_sha256"]:
        raise ValueError("pinned baseline probe changed")
    if digest(out / "baseline-audit.json") != base["audit_sha256"]:
        raise ValueError("pinned baseline audit changed")
    eligible = {k: v for k, v in old["targets"].items() if not v.get("python_only")}
    if cohort_hash(eligible) != base["eligible_sha256"]:
        raise ValueError("pinned eligible cohort changed")
    current = read(raw)
    if current["errors"] or current["versions"]["sympy"] != base["versions"]["sympy"]:
        raise ValueError("probe failed or reference version changed")
    missing = set(eligible) - current["targets"].keys()
    if missing:
        raise ValueError(f"original targets disappeared: {sorted(missing)[:5]}")
    clusters, proofs = {}, {}
    for path in sorted((out / "clusters").glob("*.json")):
        cluster = read(path)
        for name in cluster["targets"]:
            if name not in eligible or name in clusters:
                raise ValueError(f"invalid/duplicate cluster target: {name}")
            clusters[name] = cluster
    for path in sorted((out / "checkpoints").glob("*.json")):
        proof = read(path)
        if proof.get("status") != "passed":
            continue
        # Evidence is reviewed, not inferred from an operation's registration.
        for field in (
            "implementation",
            "reference",
            "both_adapters",
            "real_c",
            "protocols",
        ):
            if not proof.get(field):
                raise ValueError(f"{path}: missing {field} evidence")
        if not proof.get("records"):
            raise ValueError(f"{path}: missing executed command records")
        for record in proof["records"]:
            log = root / record["log"]
            if record["exit"] != 0 or digest(log) != record["sha256"]:
                raise ValueError(f"{path}: unsuccessful/changed log {log}")
        for name in proof["targets"]:
            if name not in clusters or name in proofs:
                raise ValueError(f"invalid/duplicate verified target: {name}")
            proofs[name] = str(path.relative_to(out))
    targets = {}
    for name, initial in sorted(eligible.items()):
        now = current["targets"][name]
        registered = bool(now["op"]) and not now.get("python_only")
        if initial["op"] and not registered:
            raise ValueError(f"baseline registration lost: {name}")
        if name in proofs and not registered:
            raise ValueError(f"verified target is not registered: {name}")
        state = (
            "baseline_registered"
            if initial["op"]
            else "verified_new"
            if name in proofs
            else "registered_unverified"
            if registered
            else "pending"
        )
        cluster = clusters.get(name, {})
        targets[name] = {
            "group": initial["group"],
            "kind": initial["kind"],
            "baseline_op": initial["op"],
            "current_op": now["op"],
            "state": state,
            "classification": cluster.get("classification", "unreviewed"),
            "cluster": cluster.get("id"),
            "evidence": proofs.get(name),
        }
    counts = Counter(t["state"] for t in targets.values())
    verified = counts["baseline_registered"] + counts["verified_new"]
    return targets, {
        "original_eligible": len(eligible),
        "original_cohort_sha256": base["eligible_sha256"],
        "baseline_registered": base["registered"],
        "verified_original_cohort": verified,
        "registered_original_cohort": sum(
            bool(t["current_op"]) for t in targets.values()
        ),
        "states": dict(counts),
        "remaining_to_milestone": max(0, base["milestone"] - verified),
        "milestone_numerically_met": verified >= base["milestone"],
        "note": "Numerical status is not full architectural/verification acceptance.",
    }


def render_progress(targets, progress, out=OUT, root=ROOT):
    """Human report derived from the reconciled identities, never edited totals."""
    lines = [
        "# Common-interface migration toward 5,000 original targets",
        "",
        "Generated by `just native-milestone`; registration is not verification.",
        "",
        f"Pinned eligible cohort: **{progress['original_eligible']:,}**; SHA-256 `{progress['original_cohort_sha256']}`.",
        "",
        "| Measure | Count |",
        "|---|---:|",
        f"| Starting registrations | {progress['baseline_registered']:,} |",
        f"| Current original-cohort registrations | {progress['registered_original_cohort']:,} |",
        f"| Verified original-cohort targets | {progress['verified_original_cohort']:,} |",
        f"| Verified new targets | {progress['states'].get('verified_new', 0):,} |",
        f"| Registered but not verified new targets | {progress['states'].get('registered_unverified', 0):,} |",
        f"| Remaining verified additions to milestone | {progress['remaining_to_milestone']:,} |",
        "",
        "Numerical progress does **not** prove final architectural or integration acceptance.",
        "",
    ]
    snapshot_path = root / "docs/audits/common-interface/snapshot.json"
    if snapshot_path.exists():
        usage = read(snapshot_path).get("totals", {}).get("usage_percent")
        if usage is not None:
            lines += [
                f"Last independently audited current-universe usage-weighted registration coverage: **{usage:.2f}%**.",
                "This is separate from the pinned original-cohort verified milestone.",
                "",
            ]
    groups = {}
    for target in targets.values():
        counts = groups.setdefault(target["group"], Counter())
        counts["eligible"] += 1
        counts[target["state"]] += 1
    lines += [
        "## Subsystem progress",
        "",
        "| Subsystem | Original eligible | Baseline | Verified new | Registered unverified |",
        "|---|---:|---:|---:|---:|",
    ]
    for name, counts in sorted(groups.items()):
        lines.append(
            f"| {name} | {counts['eligible']:,} | {counts['baseline_registered']:,} | {counts['verified_new']:,} | {counts['registered_unverified']:,} |"
        )
    lines += ["", "## Selected clusters and next dependencies", ""]
    for path in sorted((out / "clusters").glob("*.json")):
        cluster = read(path)
        lines += [
            f"### {cluster['id']}",
            "",
            f"{cluster.get('status', 'pending')}. See [{path.name}](clusters/{path.name}).",
            "",
        ]
        for dependency in cluster.get("next_dependencies", []):
            lines.append(f"- {dependency}")
        lines.append("")
    lines += [
        "Unselected targets remain explicitly unreviewed in `targets.json`.",
        "See `retirement.md` for removed policy and named retained consumers; `checkpoints/` for executed evidence.",
        "",
    ]
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--init", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    if args.init:
        initialize()
    targets, progress = reconcile()
    report = render_progress(targets, progress)
    if args.check:
        if (
            read(OUT / "targets.json") != targets
            or read(OUT / "progress.json") != progress
            or (OUT / "progress.md").read_text(encoding="utf-8") != report
        ):
            raise ValueError("milestone ledger is stale; regenerate it")
    else:
        write(OUT / "targets.json", targets)
        write(OUT / "progress.json", progress)
        (OUT / "progress.md").write_text(report, encoding="utf-8", newline="\n")
    print(json.dumps(progress, indent=2))


if __name__ == "__main__":
    main()
