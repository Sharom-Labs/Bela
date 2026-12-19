# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Compare catalog DTOs/order to a Git baseline without importing either engine."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import ast
import importlib.util
import subprocess

from just.runtime.workspace_tmp import workspace_tempdir

ROOT = Path(__file__).resolve().parents[2]


def git(*args: str) -> bytes:
    return subprocess.check_output(["git", *args], cwd=ROOT)


def load(directory: Path, name: str):
    # Share the verified, unchanged DTO vocabulary between both loads.
    for key in list(sys.modules):
        if key == "_native_case_order" or key.startswith("_native_cases_data"):
            del sys.modules[key]
    sys.path.insert(0, str(directory))
    try:
        spec = importlib.util.spec_from_file_location(
            name, directory / "_native_cases.py"
        )
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module
    finally:
        sys.path.pop(0)


def fields(value):
    """Retain DTO tags and every field; fixture classes need not define equality."""
    tag = (type(value).__module__, type(value).__qualname__)
    if isinstance(value, dict):
        return tag, tuple((fields(k), fields(v)) for k, v in value.items())
    if isinstance(value, (list, tuple)):
        return tag, tuple(map(fields, value))
    if isinstance(value, (set, frozenset)):
        return tag, tuple(sorted(map(fields, value), key=repr))
    if isinstance(value, float):
        return tag, value.hex()
    if isinstance(value, (str, bytes, int, complex)) or value is None:
        return tag, value
    if type(value).__module__ == "_native_case_types":
        return tag, fields(vars(value))
    raise TypeError(f"unsupported catalog value: {tag}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", default="8722c6c33")
    baseline = parser.parse_args().baseline
    types = "just/_native_case_types.py"
    if git("show", f"{baseline}:{types}") != (ROOT / types).read_bytes():
        raise SystemExit("DTO type definitions changed; inspect vocabulary separately")
    changed = git("diff", "--name-only", baseline, "--", "*.py").decode().splitlines()
    for source in changed:
        path = ROOT / source
        if path.is_file():
            ast.parse(path.read_text(encoding="utf-8"), filename=source)
    names = git("ls-tree", "-r", "--name-only", baseline, "just").decode().splitlines()
    selected = [
        p
        for p in names
        if p.endswith(".py")
        and (
            p.startswith("just/_native_cases_data/")
            or p
            in {
                "just/native/_native_cases.py",
                "just/native/_native_case_order.py",
                "just/_native_case_types.py",
            }
        )
    ]
    with workspace_tempdir("bela-prep-catalog-") as tmp:
        directory = Path(tmp)
        requests = "".join(f"{baseline}:{source}\n" for source in selected).encode()
        blobs = subprocess.run(
            ["git", "cat-file", "--batch"],
            cwd=ROOT,
            input=requests,
            stdout=subprocess.PIPE,
            check=True,
        ).stdout
        offset = 0
        for source in selected:
            end = blobs.index(b"\n", offset)
            size = int(blobs[offset:end].split()[-1])
            offset = end + 1
            out = directory / Path(source).relative_to("just")
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(blobs[offset : offset + size])
            offset += size + 1
        before = load(directory, "_prep_baseline_cases")
        after = load(ROOT / "just", "_prep_current_cases")
        old_fields, new_fields = fields(before.CASES), fields(after.CASES)
        if old_fields != new_fields:
            for i, (old, new) in enumerate(zip(before.CASES, after.CASES)):
                if fields(old) != fields(new):
                    raise SystemExit(f"case {i} changed: {old!r} -> {new!r}")
            raise SystemExit(
                f"case count changed: {len(before.CASES)} -> {len(after.CASES)}"
            )
        if "sympy" in sys.modules or "sympy_bela" in sys.modules:
            raise SystemExit("unexpected mathematical engine import")
        print(f"{len(after.CASES)} catalog DTOs: identical values and complete order")
        print("No SymPy/bela import, compilation, or mathematical oracle execution")


if __name__ == "__main__":
    main()
