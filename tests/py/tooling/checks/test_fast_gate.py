"""Fast-gate CLI and scheduling plan only: never run builds or child gates."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))

from just.checks import fast_gate


def test_default_plan_serializes_builds_and_bounds_each_independent_grant():
    args = fast_gate.parser().parse_args([])
    assert args.base == "main" and not args.serial
    assert args.snapshot_base is None
    steps = fast_gate.plan(args)
    assert [s.name for s in steps if s.phase == 1] == [
        "tracker",
        "check",
        "ext",
        "rustbuild",
    ]
    assert all(s.build for s in steps if s.phase == 1 and s.name != "tracker")
    assert {s.name for s in steps if s.phase == 2} == {
        "rust",
        "pyfixed",
        "quick",
        "calls",
        "layout",
    }
    for step in steps:
        assert 1 <= step.jobs <= 2
        if step.delegates_slots:
            assert step.command == ("just", "build-ext")
        else:
            assert step.argv()[:4] == ["uv", "run", "--no-sync", "just/slots.py"]
            assert step.argv()[step.argv().index("-n") + 1] == str(step.jobs)
    for name, groups in (("pyfixed", fast_gate.PYFIXED), ("quick", fast_gate.QUICK)):
        command = next(s.command for s in steps if s.name == name)
        assert command[-len(groups) :] == tuple(f"tests/py/{g}" for g in groups)
        assert command[command.index("-n") + 1] == "1"


def test_quick_adds_diff_selected_paths_without_repeating_fixed_tests():
    args = fast_gate.parser().parse_args([])
    paths = ["tests/py/solvers", "tests/py/guards/test_ode.py", "tests/py/polys"]
    steps = {step.name: step for step in fast_gate.plan(args, paths)}
    assert steps["quick"].command[-5:] == (
        "tests/py/polys",
        "tests/py/native",
        "tests/py/matrices",
        "tests/py/physics",
        "tests/py/solvers",
    )
    assert steps["pyfixed"].command[-3:] == (
        "tests/py/guards",
        "tests/py/tooling",
        "tests/py/parity",
    )


def test_explicit_flags_keep_step_scope_and_add_optional_snapshot():
    args = fast_gate.parser().parse_args(
        [
            "--base",
            "abc123",
            "--snapshot-base",
            "baseline",
            "--jobs",
            "1",
            "--serial",
            "--log-dir",
            "target/comparison",
        ]
    )
    assert args.serial and args.log_dir == Path("target/comparison")
    steps = {step.name: step for step in fast_gate.plan(args)}
    assert steps["snapshot"].command[-2:] == ("--compare", "baseline")
    assert all(step.jobs == 1 for step in steps.values())
    assert steps["rust"].command == (
        "cargo",
        "test",
        "--workspace",
        "--tests",
        "--no-fail-fast",
    )
