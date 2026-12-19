# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8"]
# ///
"""CAS harness/verifier tests against the existing local extension; no build/download."""

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))

import slots

if __name__ == "__main__":
    with slots.allot(1, label="CAS harness tests"):
        python = (
            ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        )
        result = subprocess.run(
            [
                str(python),
                "-m",
                "unittest",
                "discover",
                "-v",
                "-s",
                "tests/py/tooling/benchmarks/cas_suite",
            ],
            cwd=ROOT,
            check=False,
        )
    sys.exit(result.returncode)
