"""Offline reporting end to end, including the committed upstream witnesses."""

import importlib.metadata
import json
import os
import re
import subprocess
import sys

import pytest

from just import report


def python(*args, cwd, check=True):
    return subprocess.run(
        [sys.executable, "-X", "utf8", *map(str, args)],
        cwd=cwd,
        text=True,
        encoding="utf-8",
        capture_output=True,
        check=check,
        timeout=120,
        env={**os.environ, "UV_OFFLINE": "1", "PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"},
    )


def block(markdown, language):
    return re.search(
        rf"^(`{{3,}}){language}\n(.*?)^\1$", markdown, re.MULTILINE | re.DOTALL
    )[2]


def capture(tmp_path, expression):
    name = "report.md"
    python(report.__file__, expression, "--output", name, cwd=tmp_path)
    markdown = (tmp_path / name).read_text(encoding="utf-8")
    return json.loads(block(markdown, "json")), markdown


def replay(tmp_path, markdown, expected):
    test_path = tmp_path / "test_wrong_answer.py"
    test_path.write_text(block(markdown, "python"), encoding="utf-8")
    run = python("-m", "pytest", "-q", test_path, cwd=tmp_path, check=False)
    assert run.returncode == 0, run.stdout + run.stderr
    assert f"{expected} passed" in run.stdout


def test_file_input_and_reproducer(tmp_path):
    text = 'factor(Symbol("x", real=True)**2 - 1)'
    file = tmp_path / "input with spaces.txt"
    file.write_text(text, encoding="utf-8-sig")
    data, markdown = capture(tmp_path, file.name)
    assert data["format"] == "bela-wrong-answer/v1"
    assert data["input"] == text
    assert data["operation"] == "factor"
    assert data["environment"]["machine"] and data["environment"]["python"]
    row = data["engines"]["dialect"]
    assert row["version"] and row["status"] == "ok"
    assert row["output"] == "(x - 1)*(x + 1)"
    assert row["checks"][0]["kind"] == "proven-by-exact-check"
    replay(tmp_path, markdown, 2 if data["engines"]["sympy"]["status"] == "ok" else 1)


@pytest.mark.slow
def test_full_simplify_worker_uses_the_opt_in():
    row = report.worker("dialect", {"input": "full_simplify(sqrt(5 + 2*sqrt(6)))"})
    assert row["status"] == "ok", row
    assert row["output"] == "sqrt(2) + sqrt(3)"


@pytest.fixture
def pinned_sympy():
    try:
        version = importlib.metadata.version("sympy")
    except importlib.metadata.PackageNotFoundError:
        pytest.skip("pinned SymPy is not installed")
    if version != report.PIN:
        pytest.skip(f"found SymPy {version}, need {report.PIN}")


def test_known_sympy_resultant_sign_bug(tmp_path, pinned_sympy):
    # docs/known-differences/resultant-loses-sign-after-odd-degree-swap.md
    data, markdown = capture(tmp_path, "resultant(x, x**3 + 1, x)")
    engines = data["engines"]
    assert engines["dialect"]["output"] == "1"
    assert engines["dialect"]["checks"][0]["kind"] == "proven-by-exact-check"
    assert engines["sympy"]["output"] == "-1"
    verdict = engines["sympy"]["checks"][0]
    assert verdict["kind"] == "refuted"
    assert verdict["obligation"] == "poly-resultant"
    assert verdict["counterexample"] == {
        "expected": "Fraction(1, 1)",
        "returned": "Fraction(-1, 1)",
    }
    replay(tmp_path, markdown, 2)


def test_known_sympy_missing_primitive_term(tmp_path, pinned_sympy):
    # docs/known-differences/integrate-drops-a-symbolic-simple-pole.md
    data, markdown = capture(
        tmp_path, 'integrate(cot(Symbol("p", positive=True))/(x - 2) - 2401, x)'
    )
    engines = data["engines"]
    assert engines["dialect"]["output"] == "-2401*x + log(x - 2)*cot(p)"
    assert engines["dialect"]["checks"][0]["kind"] == "unknown"
    assert engines["sympy"]["output"] == "-2401*x"
    assert engines["sympy"]["checks"][0]["kind"] == "refuted"
    assert engines["sympy"]["checks"][0]["counterexample"]["substitutions"]
    replay(tmp_path, markdown, 2)


@pytest.mark.parametrize("version", [None, "9.0.0"])
def test_optional_reference_not_imported(monkeypatch, version):
    def installed(_):
        if version is None:
            raise importlib.metadata.PackageNotFoundError
        return version

    def unexpected_import(_):
        pytest.fail("must not import missing or unpinned SymPy")

    monkeypatch.setattr(report.importlib.metadata, "version", installed)
    monkeypatch.setattr(report.importlib, "import_module", unexpected_import)
    row = report.worker("sympy", {})
    assert row["status"] == "unavailable"
    assert report.PIN in row["reason"]


@pytest.mark.parametrize(
    "text", ["import os", "x.__class__", 'factor("not an expression")', "solve(*x)"]
)
def test_invalid_input_rejected(text):
    with pytest.raises((SyntaxError, ValueError)):
        report.compile_input(text)


def test_output_is_not_overwritten(tmp_path):
    output = tmp_path / "wrong-answer.md"
    output.write_text("keep me", encoding="utf-8")
    run = python(report.__file__, "x + 1", cwd=tmp_path, check=False)
    assert run.returncode == 2
    assert output.read_text(encoding="utf-8") == "keep me"


def test_output_created_during_collection_is_not_overwritten(tmp_path, monkeypatch):
    output = tmp_path / "wrong-answer.md"

    def collect(text, timeout):
        assert text == "x + 1"
        output.write_text("another writer", encoding="utf-8")
        return {}, None

    monkeypatch.setattr(report, "collect", collect)
    monkeypatch.setattr(sys, "argv", [str(report.__file__), "x + 1", "-o", str(output)])
    with pytest.raises(SystemExit) as exc:
        report.main()
    assert exc.value.code == 2
    assert output.read_text(encoding="utf-8") == "another writer"


def test_worker_timeout(monkeypatch):
    def expired(argv, **options):
        assert options["timeout"] == 5
        raise subprocess.TimeoutExpired(argv, 5)

    monkeypatch.setattr(report.subprocess, "run", expired)
    assert report.run_worker("native", {}, 5) == {"status": "timeout", "seconds": 5}
