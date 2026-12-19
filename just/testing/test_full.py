# /// script
# requires-python = ">=3.12"
# ///
"""Run full Python and C coverage, keeping a status for landing review."""

import argparse
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from just.checks.gate_record import atomic_json, git
from just.gate.nightly_coverage import GUARD_ENV


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference_mode", choices=("cached", "live", "refresh"))
    args = parser.parse_args()
    output = ROOT / "target/nightly-latest.json"
    env = dict(os.environ)
    env.pop(GUARD_ENV, None)
    env.pop("BELA_GATE_RUN_DIR", None)
    env.pop("SYMPY_SUITE_ONLY", None)
    stages = {
        "extension": ["just", "build-ext"],
        "python": [
            "uv",
            "run",
            "just/testing/test_python.py",
            f"--reference-mode={args.reference_mode}",
            "-n",
            "auto",
            "--dist",
            "loadfile",
            "--slow",
            "--prestart-guards",
        ],
        "report": ["uv", "run", "just/testing/test_report.py"],
    }
    record = {
        "head": git(ROOT, "rev-parse", "HEAD").strip(),
        "returncode": None,
        "stages": {},
    }
    atomic_json(output, record)
    status = 0
    for name, command in stages.items():
        code = subprocess.run(command, cwd=ROOT, env=env, check=False).returncode
        record["stages"][name] = code
        status = status or code
        atomic_json(output, record)
        if code and name == "extension":
            break
    record["returncode"] = status
    atomic_json(output, record)
    print(f"Nightly result: {output}", flush=True)
    return status


if __name__ == "__main__":
    sys.exit(main())
