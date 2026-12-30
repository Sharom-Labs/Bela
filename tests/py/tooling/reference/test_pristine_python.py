"""Import amortization must retain process, seed, crash and timeout isolation."""

# Repository paths for directly executed tooling scripts.
import sys
from contextlib import contextmanager
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
import os
import subprocess

import pytest
from pristine_python import PristinePython


@contextmanager
def open_pristine(**kwargs):
    runner = PristinePython(**kwargs)
    try:
        yield runner
    finally:
        runner.close()


@pytest.fixture(scope="module")
def reference_runner():
    # The broker shares only its pristine imports; each request below still
    # receives its own child and the request-specific RNG seed.
    with open_pristine(seed="0") as runner:
        yield runner


def test_reference_children_isolate_module_state_and_honor_hash_seed():
    seed = "42"  # Non-default: a broker that ignores the requested seed must fail.
    program = """
import os, sys, json, sympy
assert 'sympy_bela' not in sys.modules
assert not hasattr(sympy, 'pristine_test_mutation')
print(json.dumps([os.getpid(), hash('pristine-seed')]))
sympy.pristine_test_mutation = True
"""
    with open_pristine(seed=seed) as runner:
        first = runner.run(program)
        second = runner.run(program)
        assert first.returncode == 0, first.stderr
        assert second.returncode == 0, second.stderr
        pid_a, hash_a = json.loads(first.stdout)
        pid_b, hash_b = json.loads(second.stdout)
    expected = subprocess.check_output(
        [sys.executable, "-c", "print(hash('pristine-seed'))"],
        env=dict(os.environ, PYTHONHASHSEED=seed),
        text=True,
    )
    assert pid_a != pid_b
    assert hash_a == hash_b == int(expected)


@pytest.mark.parametrize("preload_bela", [False, True])
def test_pristine_timeout_and_recovery(preload_bela, request):
    def check(runner):
        runner.run("pass")  # Start the server outside the deliberately short deadline.
        with pytest.raises(subprocess.TimeoutExpired):
            runner.run("import time; time.sleep(10)", timeout=0.1)
        assert runner.run("print('alive')").stdout == "alive\n"

    if preload_bela:
        with open_pristine(preload_bela=True) as runner:
            check(runner)
    else:
        check(request.getfixturevalue("reference_runner"))


@pytest.mark.parametrize("force_exec", [False, True])
def test_a_limit_on_processor_time_counts_the_childs_own(force_exec):
    runner = PristinePython("0", preload_bela=True, force_exec=force_exec)
    try:
        # Waiting (or being stopped) is free, work is not.
        waits = runner.run("import time; time.sleep(1.5); print('done')", cpu=1)
        assert waits.stdout == "done\n"
        with pytest.raises(subprocess.TimeoutExpired):
            runner.run("while True: pass", cpu=1)
    finally:
        runner.close()


def test_pristine_captures_native_output_and_exit(reference_runner):
    result = reference_runner.run(
        "import os,sys; os.write(1,b'out'); os.write(2,b'err'); sys.exit(7)"
    )
    assert (result.returncode, result.stdout, result.stderr) == (7, "out", "err")
    result = reference_runner.run("raise ValueError('still live')")
    assert result.returncode != 0 and "ValueError: still live" in result.stderr
    assert reference_runner.run("print('recovered')").stdout == "recovered\n"


def test_pristine_exec_fallback(monkeypatch):
    import pristine_python

    monkeypatch.setattr(
        pristine_python.multiprocessing, "get_all_start_methods", lambda: ["spawn"]
    )
    runner = PristinePython("42")
    try:
        result = runner.run("import os; print(os.environ['PYTHONHASHSEED'])")
        assert result.returncode == 0 and result.stdout == "42\n"
        assert runner.process is None
    finally:
        runner.close()


@pytest.mark.parametrize("force_exec", [False, True])
def test_installed_examples_have_isolated_process_state_and_streams(
    tmp_path, force_exec
):
    first, second = tmp_path / "first", tmp_path / "second"
    first.mkdir()
    second.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith("PYTHON")}
    env["PYTHONUTF8"] = "1"
    runner = PristinePython("0", preload_bela=True, force_exec=force_exec)
    try:
        a = runner.run(
            """
import os, sys, sympy_bela
from pathlib import Path
assert sys.flags.safe_path and sys.flags.no_user_site
assert 'PYTHONPATH' not in os.environ
assert Path.cwd().name == 'first'
assert input() == 'résumé'
print(os.getpid())
os.write(2, b'native stderr\\n')
sympy_bela.example_marker = True
os.environ['EXAMPLE_MARKER'] = '1'
Path('local.txt').write_text('one')
""",
            cwd=first,
            env=env,
            input_text="résumé\n",
            cpu=15,
        )
        assert a.returncode == 0, a.stderr
        assert a.stderr == "native stderr\n"
        assert (first / "local.txt").read_text() == "one"
        b = runner.run(
            """
import os, sys, sympy_bela
from pathlib import Path
assert Path.cwd().name == 'second'
assert not Path('local.txt').exists()
assert not hasattr(sympy_bela, 'example_marker')
assert 'EXAMPLE_MARKER' not in os.environ
assert sys.stdin.read() == ''
print(os.getpid())
""",
            cwd=second,
            env=env,
            cpu=15,
        )
        assert b.returncode == 0 and b.stderr == "", b.stderr
        assert int(a.stdout) != int(b.stdout)
    finally:
        runner.close()


@pytest.mark.parametrize("cold", [False, True])
def test_pristine_main_namespace_matches_dash_c(cold, request):
    program = "import __main__; marker=42; assert __main__.marker == 42; assert '__file__' not in globals()"
    if cold:
        program += "; import sys; assert not {'sympy_bela', 'sympy'} & sys.modules.keys(); import sympy_bela"
        with open_pristine(cold=True) as runner:
            for _ in range(2):
                result = runner.run(program)
                assert result.returncode == 0, result.stderr
    else:
        result = request.getfixturevalue("reference_runner").run(program)
        assert result.returncode == 0, result.stderr


def test_pristine_reseeds_both_sympy_random_generators(reference_runner):
    import ast

    program = """
from sympy.core.random import rng, _assumptions_rng
print(repr((rng.getstate(), _assumptions_rng.getstate())))
"""
    first = reference_runner.run(program)
    second = reference_runner.run(program)
    assert first.returncode == second.returncode == 0
    # Compare full states, not one random sample with a plausible collision.
    assert first.stdout != second.stdout
    a, b = ast.literal_eval(first.stdout), ast.literal_eval(second.stdout)
    assert a[0] != b[0] and a[1] != b[1]


def test_reference_children_follow_the_reference_seed(reference_runner):
    from reference_cache import fresh_sympy

    program = """
from sympy.core.random import rng, _assumptions_rng
print(repr((rng.random(), _assumptions_rng.random())))
"""
    with fresh_sympy(7):
        first = reference_runner.run(program).stdout
    with fresh_sympy(7):
        assert reference_runner.run(program).stdout == first
    with fresh_sympy(8):
        assert reference_runner.run(program).stdout != first
    # Outside a reference computation children are reseeded randomly.
    assert reference_runner.run(program).stdout != reference_runner.run(program).stdout
