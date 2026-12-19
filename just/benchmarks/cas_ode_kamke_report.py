# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Report a completed fixed Kamke sample, without pooling it with the prefix."""

import argparse
import json
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from just.benchmarks.cas_ode_class_delta import evidence, panel, summarize
from just.benchmarks.cas_suite.ode_corpus import CACHE, digest, load
from just.benchmarks.cas_suite.ode_sample import kamke_chapter, kamke_chapter_sample


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("replay", type=Path)
    p.add_argument(
        "--require-zero-wrong",
        action="store_true",
        help="fail if either mode has a verified wrong result",
    )
    args = p.parse_args()
    corpus = {r["id"]: r for r in load()}
    expected = kamke_chapter_sample(corpus.values())
    meta = json.loads(args.replay.with_suffix(".run.json").read_text())
    if meta.get("kamke_chapters") != expected or meta["ids"] != sorted(
        i for strata in expected.values() for ids in strata.values() for i in ids
    ):
        raise ValueError("not the complete pinned chapter/class sample")
    modes, caps = panel(args.replay, digest(CACHE / "problems.json"))
    print(f"Replay SHA-256: `{digest(args.replay)}`. Caps: `{caps}`.\n")
    print(
        "| Chapter | Mode | Sampled | Returned | Exact verified | Jets checked | Wrong | Unknown | Either commercial returned | Commercial return gap |"
    )
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    wrong_ids = {}
    for mode, records in modes.items():
        wrong_ids[mode] = [
            i
            for i, row in records.items()
            if evidence(row) in {"wrong_jet", "wrong_exact"}
        ]
        chapters = defaultdict(dict)
        for i, row in records.items():
            chapters[kamke_chapter(corpus[i])][i] = row
        for chapter, selected in [*sorted(chapters.items()), ("All", records)]:
            c = defaultdict(int, summarize(selected))
            commercial = [
                row
                for i, row in selected.items()
                if any(
                    corpus[i]["published"][e] == "\x13"
                    for e in ("Maple", "Mathematica")
                )
            ]
            gap = sum(not row["solve"].get("returned") for row in commercial)
            wrong = c["wrong_jet"] + c["wrong_exact"]
            unknown = c["unknown_jet"] + c["unknown_exact"]
            print(
                f"| {chapter} | {mode} | {c['attempted']} | {c['returned']} | {c['verified_exact']} | {c['checked_jet']} | {wrong} | {unknown} | {len(commercial)} | {gap} |"
            )

    if args.require_zero_wrong and any(wrong_ids.values()):
        raise SystemExit(f"Refuted Kamke rows: {wrong_ids}")


if __name__ == "__main__":
    main()
