# /// script
# requires-python = ">=3.12"
# ///
"""Paired parent/current ordinary-engine benchmark under the same CPU grant.

Creates a temporary *distinct Cargo package*, not a worktree sharing artifacts.
Its original simplify sources come from 45057ae81. Both binaries use identical
benchmark source, profile and dependencies. No trace calls are timed. Cargo's
package identities keep the two sources' artifacts distinct. The lockfile and
temporary package are restored on exit. Run through the just recipe.
"""

import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = "45057ae81"
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))
from just import slots


def cargo(*args):
    with (
        slots.build_allot(2, "result trace benchmark: cargo build") as (jobs, _),
    ):
        subprocess.run(
            ["cargo", *args], cwd=ROOT, env=slots.environment(jobs), check=True
        )


def main():
    lock = ROOT / "Cargo.lock"
    original_lock = lock.read_bytes()
    try:
        with tempfile.TemporaryDirectory(
            prefix="trace-bench-", dir=ROOT / "crates"
        ) as tmp:
            target = Path(tmp)
            paths = subprocess.check_output(
                ["git", "ls-tree", "-r", "--name-only", BASE, "crates/bela-simplify"],
                cwd=ROOT,
                text=True,
                encoding="utf-8",
            ).splitlines()
            for path in paths:
                if "/src/" not in path and not path.endswith("Cargo.toml"):
                    continue
                destination = target / Path(path).relative_to("crates/bela-simplify")
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_bytes(
                    subprocess.check_output(["git", "show", f"{BASE}:{path}"], cwd=ROOT)
                )
            manifest = target / "Cargo.toml"
            manifest.write_text(
                manifest.read_text(encoding="utf-8").replace(
                    'name = "bela-simplify"', 'name = "bela-simplify-baseline"'
                )
                + '\n[lib]\nname = "bela_simplify"\n',
                encoding="utf-8",
            )
            examples = target / "examples"
            examples.mkdir()
            source = ROOT / "crates/bela-engine/examples/trace_disabled_bench.rs"
            (examples / source.name).write_bytes(source.read_bytes())
            binaries = []
            out = ROOT / "target/result-traces"
            out.mkdir(parents=True, exist_ok=True)
            for package, label in (
                ("bela-simplify-baseline", "parent"),
                ("bela-engine", "current"),
            ):
                cargo(
                    "build",
                    "--profile",
                    "pydev",
                    "-p",
                    package,
                    "--example",
                    "trace_disabled_bench",
                )
                built = ROOT / "target/pydev/examples/trace_disabled_bench"
                if os.name == "nt":
                    built = built.with_suffix(".exe")
                copied = out / (label + built.suffix)
                shutil.copy2(built, copied)
                binaries.append(copied)
            samples = {"parent": [], "current": []}
            expected = None
            # ABBA avoids assigning every earlier/cooler run to the parent.
            for which in (0, 1, 1, 0, 1, 0, 0, 1):
                with slots.allot(1, "paired ordinary simplify benchmark") as jobs:
                    lines = subprocess.check_output(
                        [str(binaries[which])],
                        cwd=ROOT,
                        env=slots.environment(jobs),
                        text=True,
                        encoding="utf-8",
                    ).splitlines()
                if expected is None:
                    expected = lines[0]
                assert lines[0] == expected, "benchmark outputs changed"
                samples[("parent", "current")[which]].extend(
                    float(x) for x in lines[1].split()[2:]
                )
            medians = {
                name: statistics.median(values) for name, values in samples.items()
            }
            print(
                json.dumps(
                    {
                        "base": BASE,
                        "profile": "pydev",
                        "order": "ABBA BAAB",
                        "samples_ms": samples,
                        "median_ms": medians,
                        "current_over_parent": medians["current"] / medians["parent"],
                    }
                )
            )
    finally:
        lock.write_bytes(original_lock)


if __name__ == "__main__":
    main()
