# /// script
# requires-python = ">=3.11"
# ///
"""Check Markdown Python transcripts with the interpreter of an installed wheel.

Pass the path to the Python interpreter of a clean environment containing
an installed wheel. Without a path, use the interpreter running this script.
"""

import difflib
import json
import re
import subprocess
import sys
import tempfile
from importlib.metadata import distribution
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FENCE = re.compile(r"^```([^\n]*)\n(.*?)^```$", re.MULTILINE | re.DOTALL)


def examples(source: str):
    blocks = list(FENCE.finditer(source))
    for i, block in enumerate(blocks):
        if block[1] != "python":
            continue
        output = blocks[i + 1] if i + 1 < len(blocks) else None
        if (
            output is None
            or output[1] != "text"
            or source[block.end() : output.start()].strip()
        ):
            raise ValueError("each Python example needs an adjacent text output block")
        yield block[2], output[2]


def verify_install() -> str:
    """Run the import probe in isolation, just like the examples."""
    import sympy_bela
    from sympy_bela import _sympy_bela

    dist = distribution("sympy-bela")
    direct_url = json.loads(dist.read_text("direct_url.json") or "{}")
    if not dist.read_text("WHEEL") or "dir_info" in direct_url:
        raise SystemExit("Install the wheel, not a checkout, into a fresh environment.")
    files = {dist.locate_file(f).resolve() for f in dist.files or ()}
    for module in (sympy_bela, _sympy_bela):
        if Path(module.__file__).resolve() not in files:
            raise SystemExit(
                f"Import is not from the installed wheel: {module.__file__}"
            )
    return f"bela {dist.version} from {sympy_bela.__file__}"


def main() -> int:
    if sys.argv[1:] == ["--probe-install"]:
        print(verify_install())
        return 0
    if len(sys.argv) > 2:
        sys.exit("Usage: check_user_examples.py [wheel-python]")
    interpreter = (
        str(Path(sys.argv[1]).absolute()) if len(sys.argv) == 2 else sys.executable
    )
    count = 0
    with tempfile.TemporaryDirectory() as cwd:
        runner = [interpreter, "-I", "-X", "utf8"]
        subprocess.run(
            [*runner, str(Path(__file__).resolve()), "--probe-install"],
            cwd=cwd,
            check=True,
        )
        for page in sorted((ROOT / "docs/user").glob("*.md")):
            try:
                pairs = list(examples(page.read_text(encoding="utf-8")))
            except ValueError as error:
                sys.exit(f"{page.name}: {error}")
            for index, (code, expected) in enumerate(pairs, 1):
                run = subprocess.run(
                    [*runner, "-c", code],
                    check=False,
                    cwd=cwd,
                    capture_output=True,
                    encoding="utf-8",
                )
                label = f"{page.name} example {index}"
                if run.returncode or run.stderr:
                    sys.exit(f"{label}: exit {run.returncode}\n{run.stderr}")
                if run.stdout != expected:
                    diff = "".join(
                        difflib.unified_diff(
                            expected.splitlines(keepends=True),
                            run.stdout.splitlines(keepends=True),
                            fromfile="documented output",
                            tofile="wheel output",
                        )
                    )
                    sys.exit(f"{label}: output mismatch\n{diff}")
                print(f"{label}: output matches")
                count += 1
    if not count:
        sys.exit("No Python examples found")
    print(f"Checked {count} wheel examples.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
