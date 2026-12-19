# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Audit and report a complete paired Abbasi ODE benchmark."""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))
import slots

from just.benchmarks.cas_suite.ode_report import main

if __name__ == "__main__":
    with slots.allot(1, label="ODE result audit and report"):
        main()
