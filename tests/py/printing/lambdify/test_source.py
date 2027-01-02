"""PR4: frozen original source bytes and live runtime protocol observations."""

import io
import json
import os
import re
import subprocess
import sys
import tokenize
from pathlib import Path


def _canonical_dummies(observations):
    """Renumber generated identifiers per snippet; keep all other bytes."""
    result = observations.copy()
    for key, record in observations.items():
        if len(record) != 2 or record[0] != "ok" or not isinstance(record[1], str):
            continue
        source = record[1]
        if not source.startswith(("def ", "lambda")):
            continue
        names = {}
        replacements = []
        lines = source.splitlines(keepends=True)
        for token in tokenize.generate_tokens(io.StringIO(source).readline):
            if token.type != tokenize.NAME:
                continue
            match = re.fullmatch(r"(_?Dummy_)[0-9]+", token.string)
            if match:
                name = names.setdefault(token.string, f"{match[1]}{len(names)}")
                row, start = token.start
                replacements.append((row - 1, start, token.end[1], name))
        # Replace from right to left so columns still refer to the original.
        for row, start, end, name in reversed(replacements):
            lines[row] = lines[row][:start] + name + lines[row][end:]
        result[key] = ["ok", "".join(lines)]
    return result


def test_source_callbacks_capture_and_bytes():
    from sympy_bela import _sympy_bela

    # Do not mistake an untouched/stale extension passing the old observations
    # for verification of the migration.
    assert "Add" in _sympy_bela._native_function("printing_pr4.names")("str")
    here = Path(__file__).resolve().parent
    root = next(parent for parent in here.parents if (parent / "Cargo.toml").is_file())
    env = dict(
        os.environ,
        PYTHONPATH=str(root / "python"),
        PYTHONHASHSEED="0",
        SYMPY_GROUND_TYPES="python",
    )
    process = subprocess.run(
        [sys.executable, str(here / "source_observations.py")],
        cwd=root,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )
    records = [
        line.removeprefix("PR4_OBSERVATIONS ")
        for line in process.stdout.splitlines()
        if line.startswith("PR4_OBSERVATIONS ")
    ]
    assert len(records) == 1, (process.stdout, process.stderr)
    actual = json.loads(records[0])
    expected = json.loads((here / "source_original.json").read_text())
    # Lambdified compatibility code still uses the SymPy dialect.
    imports = expected["module_tables"]["sympy"][2]
    imports[:] = [
        line.replace("from sympy_bela import ", "from sympy_bela.sympy import ", 1)
        for line in imports
    ]
    # SymPy has no Owen's T function.
    tables = expected["module_tables"]
    tables["sympy"][2][0] += "; from sympy_bela import owens_t"
    tables["scipy"][2][0] += "; from sympy_bela._numeric import owens_t"
    tables["mpmath"][2][0] += "; from sympy_bela._numeric import mpmath_owens_t as owens_t"
    # Dict mutation by a callback is Python's ordinary during-iteration
    # RuntimeError, not the old retained Rust cursor's panic.
    expected["namespace_finalizer"][1] = "RuntimeError"
    # The global Dummy counter is not part of the generated source contract.
    assert _canonical_dummies(actual) == _canonical_dummies(expected)


def test_symbolic_argument_flag_is_not_only_symbol_class():
    import sympy as sp
    import sympy_bela.sympy as sr

    for make in [
        lambda s: s.Symbol("x"),
        lambda s: s.Dummy("x"),
        lambda s: s.IndexedBase("a"),
        lambda s: s.IndexedBase("a")[1],
        lambda s: s.MatrixSymbol("A", 2, 2),
        lambda s: s.Integer(1),
        lambda s: s.sin(s.Symbol("x")),
    ]:
        assert make(sr).is_symbol is make(sp).is_symbol
