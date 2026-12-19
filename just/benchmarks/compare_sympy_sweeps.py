# /// script
# requires-python = ">=3.12"
# ///
"""Compare completed target sweeps: uv run just/benchmarks/compare_sympy_sweeps.py."""

import argparse
import csv
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from just.benchmarks._sympy_sweep_report import ENGINES, PHASES, qualifying_slowdowns

REVISIONS = ("before", "after")
IDENTITY = {"commit", "extension_sha256", "extension_path"}


def compare(before, after, destination):
    def read(directory, name):
        return json.loads((directory / name).read_text(encoding="utf-8"))

    directories = dict(zip(REVISIONS, (before, after), strict=True))
    bm, am = (read(directories[rev], "manifest.json") for rev in REVISIONS)
    for field in sorted((bm.keys() | am.keys()) - IDENTITY):
        if field not in bm or field not in am or bm[field] != am[field]:
            raise ValueError(f"Incompatible benchmark manifests: {field}")
    if bm["extension_sha256"] == am["extension_sha256"]:
        raise ValueError("The two extensions must differ")

    targets = {node for ids in bm["targets"].values() for node in ids}
    if not targets:
        raise ValueError("No target inventory in the manifests")
    summaries = {
        rev: read(directory, "summary.json") for rev, directory in directories.items()
    }
    pairs = targets.copy()
    for rev, summary in summaries.items():
        matched, unpaired = set(summary["matched"]), set(summary["unpaired"])
        if matched | unpaired != targets or matched & unpaired:
            raise ValueError(
                f"{rev} summary does not account for the exact target inventory"
            )
        pairs &= matched

    columns = [
        (rev, phase, engine, metric)
        for rev in REVISIONS
        for phase in PHASES
        for engine in ENGINES
        for metric in ("wall_ns", "cpu_ns")
    ]
    with destination.open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(
            [
                "node",
                "before_status",
                "after_status",
                *("_".join(col) for col in columns),
            ]
        )
        for node in sorted(targets):
            statuses = [
                json.dumps(summary["unpaired"][node], sort_keys=True)
                if node in summary["unpaired"]
                else "pass"
                for summary in summaries.values()
            ]
            times = [
                summaries[rev]["matched"][node][phase][engine][metric]
                if node in summaries[rev]["matched"]
                else ""
                for rev, phase, engine, metric in columns
            ]
            writer.writerow([node, *statuses, *times])
    return (
        len(pairs),
        len(targets - pairs),
        {
            rev: qualifying_slowdowns(
                {node: summary["matched"][node] for node in pairs}
            )
            for rev, summary in summaries.items()
        },
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("before", "after", "destination"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    matched, unavailable, counts = compare(args.before, args.after, args.destination)
    for rev, values in counts.items():
        print(rev, values)
    print(f"{matched} matched on both revisions; {unavailable} unavailable")


if __name__ == "__main__":
    main()
