"""The diagnostic may omit unrelated imports, never assertions or real needs."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import hashlib
import json
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[4]


@pytest.mark.parametrize(
    ("source", "status"),
    [
        (
            (
                "from sympy import Integer\n"
                "from sympy.intentionally_missing import unused\n"
                "def test_case():\n"
                "    assert Integer(1) + Integer(1) == Integer(2)\n"
            ),
            "pass",
        ),
        (
            "def test_case():\n    assert False, 'original assertion must execute'\n",
            "fail",
        ),
        (
            (
                "from sympy.intentionally_missing import needed\n"
                "def test_case():\n"
                "    assert needed\n"
            ),
            "dependency_blocked",
        ),
        (
            (
                "def test_case():\n"
                "    from sympy.intentionally_missing import needed\n"
                "    assert needed\n"
            ),
            "fail",
        ),
        (
            (
                "from sympy import Integer\n"
                "def helper():\n"
                "    return Integer(2)\n"
                "def test_case():\n"
                "    assert helper() == Integer(2)\n"
            ),
            "pass",
        ),
    ],
)
def test_dependency_slice_retains_original_body_and_transitive_globals(
    tmp_path, source, status
):
    # These deliberately synthetic harness controls are never upstream evidence.
    relative = "core/tests/test_contract.py"
    path = tmp_path / relative
    path.parent.mkdir(parents=True)
    path.write_text(source)
    result = subprocess.run(
        [
            sys.executable,
            str(ROOT / "just/reference/replay_master_dependencies.py"),
            "--upstream",
            str(tmp_path),
            "--case",
            relative + "::test_case",
        ],
        check=True,
        capture_output=True,
        text=True,
        timeout=15,
    )
    observation = json.loads(result.stdout)
    assert observation["status"] == status
    assert observation["static_asserts"] == 1
    assert observation["source_sha256"] == hashlib.sha256(source.encode()).hexdigest()
    assert observation["original_function_ast_verified_except_import_roots"] is True
