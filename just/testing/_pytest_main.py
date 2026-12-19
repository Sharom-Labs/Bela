# /// script
# requires-python = ">=3.12"
# dependencies = ["pytest"]
# ///
"""Project-environment pytest entry with isolated CLI argv and a safe spawn guard.

Invoke with ``uv run --no-sync python just/testing/_pytest_main.py ...``, not as an
isolated uv script: tests need the project's installed native extension.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


def main() -> int:
    import pytest

    args = sys.argv[1:]
    sys.path.insert(0, str((Path(__file__).resolve().parents[2])))
    # CLI-main unit tests must not mistake pytest's options for their own.
    # A real guarded entry file also permits forkserver/spawn re-imports.
    sys.argv = ["pytest"]
    return pytest.main(args)


if __name__ == "__main__":
    raise SystemExit(main())
