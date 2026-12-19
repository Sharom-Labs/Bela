# /// script
# requires-python = ">=3.12"
# ///
"""Profile guarded upstream tests, separating test windows from imports/waits.

Native sampling uses samply and exec-based children: macOS samply does not
capture our fork-without-exec workers. The separate Python call profile uses
the normal startup backend. cProfile self times are diagnostic, not an exact
language partition: implicit native operator slots can be charged to callers.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import bisect
import gzip
import json
import os
import shutil
import subprocess
from collections import Counter

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def metadata(directory):
    return {
        str(data["pid"]): data
        for file in directory.glob("*.json")
        if "pid" in (data := json.loads(file.read_text(encoding="utf-8")))
    }


def native_summary(path, children):
    with gzip.open(path, "rt") as source:
        profile = json.load(source)
    symbols = json.loads(path.with_suffix(".syms.json").read_text(encoding="utf-8"))
    symbol_libs = {lib["debug_name"]: lib for lib in symbols["data"]}
    symbol_strings = symbols["string_table"]
    address_names = {}
    for index, lib in enumerate(profile["libs"]):
        if info := symbol_libs.get(lib["debugName"]):
            address_names[index] = {
                address: symbol_strings[info["symbol_table"][symbol]["symbol"]]
                for address, symbol in info["known_addresses"]
            }
    totals = Counter()
    cpu_unit = profile["meta"].get("sampleUnits", {}).get("threadCPUDelta", "µs")
    cpu_scale = {"ns": 1e9, "µs": 1e6, "us": 1e6, "ms": 1e3}[cpu_unit]
    covered = set()
    samples = 0
    for thread in profile["threads"]:
        if not (child := children.get(str(thread["pid"]))):
            continue
        covered.add(str(thread["pid"]))
        intervals = child["intervals"]
        starts = [row["start"] for row in intervals]
        strings = thread["stringArray"]
        frames, funcs, resources = (
            thread["frameTable"],
            thread["funcTable"],
            thread["resourceTable"],
        )
        frame_kinds = []
        for i, func in enumerate(frames["func"]):
            resource = funcs["resource"][func]
            lib = (
                resources["lib"][resource]
                if resource is not None and resource >= 0
                else None
            )
            name = strings[funcs["name"][func]]
            if lib is not None:
                name = address_names.get(lib, {}).get(frames["address"][i], name)
            library = profile["libs"][lib]["name"] if lib is not None else ""
            if "_sympy_bela" in library:
                frame_kinds.append("bela_native")
            elif "EvalFrame" in name or "_TAIL_CALL_" in name:
                frame_kinds.append("python_execution")
            else:
                frame_kinds.append(None)
        stacks = thread["stackTable"]
        kinds = []
        for frame, prefix in zip(stacks["frame"], stacks["prefix"]):
            kinds.append(
                frame_kinds[frame] or (kinds[prefix] if prefix is not None else "other")
            )
        rows = thread["samples"]
        for i, (stamp, stack) in enumerate(zip(rows["time"], rows["stack"])):
            when = profile["meta"]["startTime"] / 1000 + stamp / 1000
            slot = bisect.bisect_right(starts, when) - 1
            if slot < 0 or when > intervals[slot]["end"] or stack is None:
                continue
            # CPU-delta weighting excludes sleeping samples. Clip the boundary
            # sample so earlier import work isn't assigned to a test window.
            delta = rows.get("threadCPUDelta", [None] * rows["length"])[i]
            seconds = (delta / cpu_scale) if delta is not None else 0.005
            seconds = min(seconds, when - starts[slot])
            totals[kinds[stack]] += max(0, seconds)
            samples += 1
    if len(covered) != len(children):
        raise RuntimeError(f"sampler captured {len(covered)}/{len(children)} children")
    return {
        "cpu_weighted_seconds": dict(totals),
        "test_window_samples": samples,
        "sampled_children": len(covered),
        "metadata_children": len(children),
        "child_test_cpu_seconds": sum(
            row["cpu"] for child in children.values() for row in child["intervals"]
        ),
    }


def python_summary(children):
    totals, hottest = Counter(), Counter()
    for child in children.values():
        for file, line, name, primitive, calls, own, cumulative in child["stats"]:
            normalized = file.replace("\\", "/")
            if "/bela/" in normalized and "/python/sympy_bela/" in normalized:
                category = "bela_python"
            elif "/sympy/" in normalized and "/tests/" in normalized:
                category = "upstream_test_code"
            elif "/sympy/" in normalized:
                category = "sympy_support"
            elif file == "~":
                category = (
                    "native_bindings" if "sympy_bela._sympy_bela" in name else "other_builtins"
                )
            elif normalized.endswith("/bench/sympy_suite.py"):
                category = "runner"
            else:
                category = "other_python"
            totals[category] += own
            hottest[f"{file}:{line}::{name}"] += own
    return {"self_seconds": dict(totals), "top_self": hottest.most_common(30)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=["native", "python", "both"], default="both")
    parser.add_argument(
        "--output", type=Path, default=ROOT / "target/profiles/guard-attribution"
    )
    args = parser.parse_args()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    summary = {}
    for mode in ["native", "python"] if args.mode == "both" else [args.mode]:
        directory = args.output / mode
        directory.mkdir(exist_ok=True)
        if list(directory.glob("*.json")):
            parser.error(f"use a new output directory; existing data in {directory}")
        env = dict(
            os.environ,
            PYTHONHASHSEED="0",
            BELA_GUARD_PROFILE_DIR=str(directory),
            BELA_GUARD_PROFILE_MODE=mode,
        )
        command = [
            str(PY),
            str(ROOT / "just/testing/profile_guard_startup.py"),
            "--output",
            str(args.output / f"{mode}-run.json"),
        ]
        if mode == "native":
            sampler = shutil.which("samply")
            if sampler is None:
                parser.error("native mode requires samply; use --mode python otherwise")
            command += ["--startup", "subprocess"]
            command = [
                sampler,
                "record",
                "--save-only",
                "--rate",
                "200",
                "--unstable-presymbolicate",
                "-o",
                str(args.output / "native.json.gz"),
                "--",
                *command,
            ]
        print(f"Profiling {mode}; child data: {directory}", flush=True)
        with (args.output / f"{mode}.log").open("w") as log:
            subprocess.run(
                command,
                cwd=ROOT,
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
                check=True,
            )
        children = metadata(directory)
        run = json.loads((args.output / f"{mode}-run.json").read_text(encoding="utf-8"))
        if len(children) != len(run["files"]):
            raise RuntimeError("incomplete child metadata")
        summary[mode] = (
            native_summary(args.output / "native.json.gz", children)
            if mode == "native"
            else python_summary(children)
        )
        summary[mode]["batch_wall_seconds"] = run["wall_seconds"]
        summary[mode]["test_invocations"] = sum(
            len(child["intervals"]) for child in children.values()
        )
        (args.output / "summary.json").write_text(
            json.dumps(summary, indent=2), encoding="utf-8", newline="\n"
        )
        print(json.dumps(summary[mode], indent=2), flush=True)
    print(f"Artifact: {args.output / 'summary.json'}")


if __name__ == "__main__":
    main()
