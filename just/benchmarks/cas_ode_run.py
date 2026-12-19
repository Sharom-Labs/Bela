# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Run the Abbasi ODE extension of the existing CAS benchmark harness."""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))
from just.benchmarks.cas_suite.ode_runner import main

if __name__ == "__main__":
    main()
