"""Recipe runner defaults to caching without caching any bela execution."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
from contextlib import contextmanager
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[4]


@pytest.fixture
def runner(monkeypatch):
    spec = importlib.util.spec_from_file_location(
        "python_runner", ROOT / "just" / "testing/test_python.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    # Recorded instead of taking real machine-wide slots inside a test.
    module.requests = []
    # Not the elastic ceiling of the command running this test.
    monkeypatch.delenv("BELA_SLOTS_MAX", raising=False)

    @contextmanager
    def allot(want, label=None, **options):
        module.requests.append(want)
        yield 3

    monkeypatch.setattr(module.slots, "allot", allot)
    return module


@pytest.mark.parametrize(
    "mode",
    [
        None,
        "live",
        "refresh",
        "cached",
        "reference_mode=cached",
        "reference_mode=live",
        "reference_mode=refresh",
    ],
)
def test_mode_environment_arguments_and_exit_code(runner, monkeypatch, mode):
    monkeypatch.delenv("BELA_TEST_TIMELINE_DIR", raising=False)
    monkeypatch.delenv("BELA_GATE_RUN_DIR", raising=False)
    monkeypatch.setenv("VIRTUAL_ENV", "temporary-script-environment")
    monkeypatch.setenv("PYTHONHASHSEED", "random")
    monkeypatch.setenv("SYMPY_SUITE_ONLY", "polys")
    calls = []

    def run(cmd, **kwargs):
        calls.append((cmd, kwargs))
        return SimpleNamespace(returncode=7)

    monkeypatch.setattr(runner.subprocess, "run", run)
    argv = ["tests/py/integrals", "-n", "4", "--slow", "-k", "same_as_sympy"]
    pytest_args = argv.copy()
    if mode:
        argv += [f"--reference-mode={mode}"]
    assert runner.run_pytest(argv) == 7
    cmd, options = calls[0]
    assert cmd == [
        "uv",
        "run",
        "--no-sync",
        "pytest",
        "-p",
        "just.testing.pytest_progress",
        "-p",
        "just.testing.pytest_durations",
        f"--reference-mode={(mode or 'cached').removeprefix('reference_mode=')}",
        "--durations=20",
        "-n",
        "3",
        *[arg for arg in pytest_args if arg not in ("-n", "4")],
    ]
    assert runner.requests == [4]
    assert options["env"]["BELA_SLOTS"] == "3"
    assert options["env"]["PYTHONHASHSEED"] == "0"
    assert options["env"]["PYTHONPATH"].split(runner.os.pathsep)[:2] == [
        str(ROOT),
        str(ROOT / "just"),
    ]
    assert "VIRTUAL_ENV" not in options["env"]
    assert options["env"]["SYMPY_SUITE_ONLY"] == "polys"
    assert options["cwd"] == ROOT
    assert options["check"] is False
    assert runner.os.environ["PYTHONHASHSEED"] == "random"


@pytest.mark.parametrize(("request_count", "expected"), [(6, ["-n", "3"]), (0, [])])
def test_xdist_uses_the_actual_fixed_grant(
    runner, monkeypatch, request_count, expected
):
    monkeypatch.setenv("BELA_SLOTS_MAX", "6")

    @contextmanager
    def fixed_grant(want, label, *, elastic=False):
        assert not elastic
        yield 3 if want > 1 else 1

    monkeypatch.setattr(runner.slots, "allot", fixed_grant)
    calls = []
    monkeypatch.setattr(
        runner.subprocess,
        "run",
        lambda cmd, **kwargs: calls.append(cmd) or SimpleNamespace(returncode=0),
    )
    assert runner.run_pytest(["-n", str(request_count), "tests/py/core"]) == 0
    (cmd,) = calls
    assert cmd[cmd.index("--durations=20") + 1 : -1] == expected


def test_explicit_durations_replace_the_default_report(runner, monkeypatch):
    calls = []
    monkeypatch.setattr(
        runner.subprocess,
        "run",
        lambda cmd, **kw: calls.append(cmd) or SimpleNamespace(returncode=0),
    )
    assert runner.run_pytest(["tests/py/core", "--durations=5"]) == 0
    assert "--durations=5" in calls[0]
    assert "--durations=20" not in calls[0]


def test_invalid_mode_does_not_launch_pytest(runner, monkeypatch):
    def unexpected(*args, **kwargs):
        raise AssertionError("should reject mode before launching")

    monkeypatch.setattr(runner.subprocess, "run", unexpected)
    with pytest.raises(SystemExit) as error:
        runner.run_pytest(["--reference-mode=invalid"])
    assert error.value.code == 2


def test_opt_in_timeline_is_forwarded_without_changing_reference_mode(
    runner, monkeypatch, tmp_path
):
    monkeypatch.setenv("BELA_TEST_TIMELINE_DIR", str(tmp_path))
    calls = []
    monkeypatch.setattr(
        runner.subprocess,
        "run",
        lambda cmd, **kw: calls.append((cmd, kw)) or SimpleNamespace(returncode=0),
    )
    assert runner.run_pytest(["--reference-mode=live", "tests/py/core"]) == 0
    cmd, kw = calls[0]
    index = cmd.index("just.testing.pytest_timeline")
    assert cmd[index - 1 : index + 1] == ["-p", "just.testing.pytest_timeline"]
    assert "--reference-mode=live" in cmd
    assert kw["env"]["BELA_TEST_TIMELINE_DIR"] == str(tmp_path)


def test_worker_environment_limits_nested_native_threads(runner, monkeypatch):
    monkeypatch.setenv("OPENBLAS_NUM_THREADS", "64")
    monkeypatch.setenv("OMP_NUM_THREADS", "64")
    calls = []
    monkeypatch.setattr(
        runner.subprocess,
        "run",
        lambda *a, **k: calls.append(k) or SimpleNamespace(returncode=0),
    )
    assert runner.run_pytest([]) == 0
    assert calls[0]["env"]["OPENBLAS_NUM_THREADS"] == "1"
    assert calls[0]["env"]["OMP_NUM_THREADS"] == "1"
    assert runner.os.environ["OPENBLAS_NUM_THREADS"] == "64"


def _matrix_runner(monkeypatch, tmp_path, versions):
    """The matrix runner with uv/pytest replaced by a recorder."""
    spec = importlib.util.spec_from_file_location(
        "matrix_runner", ROOT / "just/testing/test_python_matrix.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    monkeypatch.setattr(module, "OUT", tmp_path)
    monkeypatch.setenv("VIRTUAL_ENV", "unrelated-environment")
    calls = []

    def run(cmd, *, env=None, check=False, capture=False):
        cmd = [str(c) for c in cmd]
        calls.append((cmd, env))
        stdout = ""
        if cmd[:3] == ["uv", "python", "find"]:
            if cmd[-1] not in versions:
                return SimpleNamespace(returncode=2, stdout="")
            stdout = f"/py/{cmd[-1]}"
        elif cmd[0].startswith("/py/"):
            stdout = versions[cmd[0][4:]]
        elif "build" in cmd:
            out = Path(cmd[cmd.index("--out-dir") + 1])
            out.mkdir(parents=True)
            tag = (
                "cp311-cp311"
                if any(
                    arg.startswith(
                        "--config-setting=maturin.build-args=--no-default-features"
                    )
                    for arg in cmd
                )
                else "cp312-abi3"
            )
            (out / f"sympy_bela-0.1.0-{tag}-any.whl").write_text("")
        return SimpleNamespace(returncode=0, stdout=stdout)

    monkeypatch.setattr(module, "run", run)
    return module, calls


def test_python_matrix_builds_once_and_isolates_each_version(monkeypatch, tmp_path):
    module, calls = _matrix_runner(
        monkeypatch, tmp_path, {"3.12": "3.12.12", "3.15": "3.15.0a7"}
    )
    status = module.main(["--python", "3.12", "--python", "3.15", "--no-install"])
    builds = [cmd for cmd, _ in calls if "build" in cmd]
    assert len(builds) == 1 and builds[0][1].endswith("slots.py")
    tests = [(cmd, env) for cmd, env in calls if cmd[1].endswith("test_python.py")]
    assert len(tests) == 2
    environments = set()
    for (cmd, env), label in zip(tests, ["py3.12.12", "py3.15.0a7"]):
        venv = tmp_path / label
        assert env["UV_PROJECT_ENVIRONMENT"] == str(venv)
        assert "VIRTUAL_ENV" not in env
        assert env["SYMPY_SUITE_ONLY"] == module.DEFAULT_GUARD
        # SymPy references come from the same interpreter.
        assert "--reference-mode=live" in cmd
        selection = list(module.DEFAULT_SELECTION)
        assert cmd[-len(selection) :] == selection
        environments.add(env["UV_PROJECT_ENVIRONMENT"])
        assert not venv.exists()
    assert len(environments) == 2
    # The recorder writes no JUnit report, so nothing counts as passed.
    assert status == 0
    syncs = [cmd for cmd, _ in calls if "sync" in cmd]
    assert all("--frozen" in cmd and "--no-install-project" in cmd for cmd in syncs)
    assert not (tmp_path / "dist").exists()


def test_python_matrix_uses_a_separate_full_abi_wheel_for_311(monkeypatch, tmp_path):
    module, calls = _matrix_runner(
        monkeypatch, tmp_path, {"3.11": "3.11.15", "3.12": "3.12.13", "3.14": "3.14.5"}
    )
    monkeypatch.setenv("MATURIN_PEP517_ARGS", "--no-default-features")
    monkeypatch.setenv("UV_PYTHON", "3.99")
    assert (
        module.main(["--python", "3.11", "--python", "3.12", "--python", "3.14"]) == 0
    )
    ((native, native_env), (stable, stable_env)) = [
        (cmd, env) for cmd, env in calls if "build" in cmd
    ]
    assert native[native.index("--python") + 1] == "/py/3.11"
    flags = (
        "--config-setting=maturin.build-args=--no-default-features --features=mimalloc"
    )
    assert flags in native and flags not in stable
    for env in (native_env, stable_env):
        assert "MATURIN_PEP517_ARGS" not in env
        assert "UV_PYTHON" not in env
    installed = [cmd[-1] for cmd, _ in calls if "--reinstall" in cmd]
    assert len(installed) == 3
    assert "-cp311-cp311-" in installed[0]
    assert installed[1] == installed[2] and "-cp312-abi3-" in installed[1]


def test_python_matrix_reports_missing_interpreters_and_custom_selection(
    monkeypatch, tmp_path
):
    module, calls = _matrix_runner(monkeypatch, tmp_path, {"3.13": "3.13.3"})
    monkeypatch.setenv("SYMPY_SUITE_ONLY", "core")
    status = module.main(
        ["--python", "3.99", "--python", "3.13", "--no-install", "--no-guard", "--"]
        + ["tests/py/tooling/runtime/test_slots.py", "-q"]
    )
    assert status == 1  # 3.99 is unavailable
    assert not any(cmd[:3] == ["uv", "python", "install"] for cmd, _ in calls)
    ((cmd, env),) = [(c, e) for c, e in calls if c[1].endswith("test_python.py")]
    assert cmd[-3:] == [
        "tests/py/tooling/runtime/test_slots.py",
        "-q",
        "--ignore=tests/py/guards/test_sympy_suite.py",
    ]
    assert "SYMPY_SUITE_ONLY" not in env
    summary = (tmp_path / "summary.json").read_text()
    assert '"unavailable"' in summary


@pytest.mark.parametrize(
    "args,want,rest",
    [
        (["-n", "auto", "-q"], "total", ["-q"]),
        (["-n4", "x"], 4, ["x"]),
        (["--numprocesses=2"], 2, []),
        (["--numprocesses", "logical"], "total", []),
        (["-q", "--no-header"], 0, ["-q", "--no-header"]),
    ],
)
def test_worker_request_parsing(runner, args, want, rest):
    expected = runner.slots.TOTAL if want == "total" else want
    assert runner.workers(args) == (expected, rest)


def test_paths_joined_into_one_argument_are_separate_paths(runner, monkeypatch):
    """`test_python.py $FILES` in zsh, which does not split the variable."""
    calls = []
    monkeypatch.setattr(
        runner.subprocess,
        "run",
        lambda cmd, **kwargs: calls.append(cmd) or SimpleNamespace(returncode=0),
    )
    here = "tests/py/tooling/testing/test_python_runner.py"
    paths = [here, f"{here}::test_a", "tests/py/native"]
    selection = ["-k", "one or two", f"{here}::test_b[p q]"]
    assert runner.run_pytest(["\n".join(paths), *selection]) == 0
    assert calls[-1][-6:] == [*paths, *selection]
