# /// script
# requires-python = ">=3.12"
# ///
"""Run tests/py/sage with SageMath, with and without Bela in place of SymPy.

    just test-sage --sage /path/to/sage
    just test-sage --sage /path/to/sage --wheel dist/<wheel> -k limit

SageMath's own installation is not changed: Bela and SageMath's settings are
in a temporary folder. Without --wheel, the package of this checkout is used
(`just setup` builds it). Other arguments go to pytest.
"""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TESTS = ROOT / "tests/py/sage"
STARTUP = ROOT / "packaging/wheel/purelib"


def install(site, wheel):
    """Put the package into the empty folder `site`."""
    site.mkdir(parents=True)
    if wheel is None:
        (site / "sympy_bela").symlink_to(ROOT / "python/sympy_bela")
        for file in STARTUP.iterdir():
            if file.is_file():
                shutil.copy(file, site)
        return
    with zipfile.ZipFile(wheel) as archive:
        archive.extractall(site)
    for data in site.glob("*.data/purelib"):
        for file in data.iterdir():
            shutil.move(file, site)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--sage", default=shutil.which("sage"), help="the sage command")
    parser.add_argument("--wheel", type=Path, help="test this wheel")
    parser.add_argument(
        "--only",
        choices=("beside", "instead"),
        help="only the tests beside SymPy, or those with Bela instead of it",
    )
    options, pytest_arguments = parser.parse_known_args()
    if not options.sage:
        parser.error("SageMath not found; give its command with --sage")
    with tempfile.TemporaryDirectory(prefix="bela-sage-") as folder:
        folder = Path(folder)
        environment = {
            **os.environ,
            "PYTHONDONTWRITEBYTECODE": "1",
            "PYTHONUSERBASE": str(folder / "base"),
            "DOT_SAGE": str(folder / "settings"),
        }
        environment.pop("BELA_AUTO", None)
        site = subprocess.check_output(
            [options.sage, "-python", "-m", "site", "--user-site"],
            env=environment,
            text=True,
        ).strip()
        install(Path(site), options.wheel)
        status = 0
        for name, extra in (("beside", {}), ("instead", {"BELA_AUTO": "1"})):
            if options.only not in (None, name):
                continue
            print(f"== Bela {name} SymPy ==", flush=True)
            command = [
                options.sage,
                "-python",
                "-m",
                "pytest",
                "--noconftest",
                "-p",
                "no:cacheprovider",
                # Longer reports print SageMath's source, which is GPL code.
                "--tb=line",
                *(pytest_arguments or ["-q"]),
            ]
            if not any(a.startswith("tests/") for a in pytest_arguments):
                command.append(str(TESTS))
            done = subprocess.run(
                command, cwd=ROOT, env=environment | extra, check=False
            )
            # 5: no test selected, as with -k for one of the two runs
            if done.returncode not in (0, 5):
                status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())
