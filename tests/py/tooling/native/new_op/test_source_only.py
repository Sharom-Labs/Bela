"""Source-only scaffolding must work before rebuilding an editable extension."""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
SCRIPT = ROOT / "just" / "native/new_op.py"


def run(*args, forbid_bela=False):
    command = [sys.executable]
    if forbid_bela:
        command += [
            "-c",
            """
import runpy
import sys

class Forbidbela:
    def find_spec(self, fullname, *args):
        if fullname == 'sympy_bela' or fullname.startswith('sympy_bela.'):
            raise AssertionError(f'source-only scaffolding imported {fullname}')

assert 'sympy_bela' not in sys.modules
sys.meta_path.insert(0, Forbidbela())
runpy.run_path(sys.argv.pop(1), run_name='__main__')
""",
        ]
    return subprocess.run(
        [*command, str(SCRIPT), "--module", "source_only_test", *args],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=False,
    )


def test_source_only_class_plan_uses_source_methods():
    result = run(
        "--class",
        "sympy.polys.monomials.Monomial",
        "--source-only",
        "--flag",
        "borrow_objects",
        forbid_bela=True,
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert "16 operation(s)" in result.stdout
    assert '"sympy.polys.monomials.Monomial.__init__"' in result.stdout
    assert '"sympy.polys.monomials.Monomial.__floordiv__"' in result.stdout
    assert '"sympy.polys.monomials.Monomial.__getstate__"' not in result.stdout
    assert ".borrow_objects()" in result.stdout
    assert "plan only" in result.stdout
    assert "native_coverage" not in result.stderr


def test_source_only_requires_a_class():
    result = run("--source-only")
    assert result.returncode == 2
    assert "--source-only requires --class" in result.stderr


def test_source_only_cannot_request_missing_coverage():
    result = run(
        "--class",
        "sympy.polys.monomials.Monomial",
        "--source-only",
        "--missing",
        "polys",
    )
    assert result.returncode == 2
    assert "cannot combine with --missing" in result.stderr
