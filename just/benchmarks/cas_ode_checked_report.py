# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Summarize checked and refuted answers in a complete bela corpus run."""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))
import slots

from just.benchmarks.cas_suite.ode_checked_report import main

if __name__ == "__main__":
    with slots.allot(1, label="ODE checked answer report"):
        main()
