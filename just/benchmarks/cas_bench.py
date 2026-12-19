# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Multi-system CAS integration benchmark (SymPy, bela, bela+Rubi, FriCAS).

See docs/notes/cas-integration-benchmark.md and `--help`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from just.benchmarks.cas_suite.bench import main

if __name__ == "__main__":
    main()
