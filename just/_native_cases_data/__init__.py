"""Import path for the reviewed shared-API fixtures in tests/corpora/native_cases."""

from pathlib import Path

CASE_DIR = Path(__file__).resolve().parents[2] / "tests/corpora/native_cases"
__path__ = [str(CASE_DIR)]
