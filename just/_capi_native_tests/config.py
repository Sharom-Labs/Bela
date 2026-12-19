"""Generator paths, independent of the entry point working directory."""

import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests" / "c" / "native_ops.c"
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
ENTRYPOINT = ROOT / "just" / "capi/gen_capi_native_tests.py"
