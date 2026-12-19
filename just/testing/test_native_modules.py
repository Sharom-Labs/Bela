# /// script
# requires-python = ">=3.12"
# ///
"""Fast std-only build-script tests, including real nested Rust resolution."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import os
import tempfile

import slots

ROOT = Path(__file__).resolve().parents[2]


def main() -> None:
    from architecture.native_base import audit_tree

    errors, _ = audit_tree(ROOT)
    if errors:
        raise SystemExit("native-base structural ratchet:\n" + "\n".join(errors))
    with tempfile.TemporaryDirectory(prefix="bela-module-tests-") as directory:
        executable = Path(directory) / ("modules.exe" if os.name == "nt" else "modules")
        slots.run(
            [
                "rustc",
                "--edition=2024",
                "--test",
                str(ROOT / "crates/bela-native-build/src/lib.rs"),
                "-o",
                str(executable),
            ],
            check=True,
            build=True,
            want=1,
        )
        slots.run([str(executable), "--test-threads=1"], check=True, want=1)


if __name__ == "__main__":
    main()
