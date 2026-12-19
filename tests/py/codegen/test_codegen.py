"""Code generation: emitted Python and C++ agree with direct evaluation."""

import math
import random
import shutil
import subprocess

import pytest
import sympy_bela as _extensions
import sympy_bela._engine_tools
import sympy_bela._engine
import sympy_bela.sympy as s
from workloads import backends, kinematic_chain


def workload():
    inputs, outputs = kinematic_chain.build(backends.sympy_bela())
    jac = [
        d for row in _extensions._engine_tools.jacobian(outputs, inputs) for d in row
    ]
    return inputs, outputs + jac


def point(inputs):
    rng = random.Random(5)
    return [rng.uniform(0.2, 1.2) for _ in inputs]


def run_python(src: str, values):
    ns: dict = {}
    exec(compile(src, "<generated>", "exec"), ns)  # noqa: S102 -- testing generated code
    return ns["evaluate"](values)


def assert_close(got, want, rel=1e-8):
    assert len(got) == len(want)
    for i, (g, w) in enumerate(zip(got, want)):
        assert abs(g - w) <= rel * max(1.0, abs(w)), (i, g, w)


def test_program_and_python_output_match_evaluation():
    inputs, outs = workload()
    p = _extensions._engine.Program(inputs, outs)
    values = point(inputs)
    direct = _extensions._engine_tools.evaluate_floats(outs, dict(zip(inputs, values)))
    assert_close(p.evaluate(values), direct)
    assert run_python(p.to_python(), values) == p.evaluate(values)
    flops = p.flops()
    assert flops["total"] == sum(v for k, v in flops.items() if k != "total")
    # Regression ceiling. With SymPy's semantics (numbers distributed over
    # sums) the workload Jacobian lowers to about 6,260 FLOPs; see
    # docs/plan/sympy-exact-v1.md. (v0, without distribution: 2,676.)
    assert flops["total"] < 6500


def test_numpy_output_vectorizes():
    np = pytest.importorskip("numpy")
    x, y = s.symbols("x y")
    p = _extensions._engine.Program(
        [x, y], [s.sin(x * y) + s.atan2(y, x), s.sqrt(x) / y]
    )
    xs, ys = np.linspace(0.1, 1, 5), np.linspace(1, 2, 5)
    ns: dict = {}
    exec(p.to_python(module="numpy"), ns)  # noqa: S102 -- testing generated code
    got = ns["evaluate"]((xs, ys))
    for k in range(5):
        want = p.evaluate([xs[k], ys[k]])
        assert got[0][k] == pytest.approx(want[0]) and got[1][k] == pytest.approx(
            want[1]
        )


def test_cse_matches_sympy_shape():
    x, y = s.symbols("x y")
    e = s.sin(x + y)
    repl, reduced = s.cse([e * x, e**2 + e])
    assert repl == [(s.Symbol("x0"), e)]
    assert reduced == [s.Symbol("x0") * x, s.Symbol("x0") ** 2 + s.Symbol("x0")]
    repl, reduced = s.cse(e * x)
    assert repl == [] and reduced == [e * x]


def test_special_inputs_and_errors():
    x, lam = s.Symbol("x"), s.Symbol("lambda")
    src = _extensions._engine.Program([x, lam], [x * lam]).to_python()
    assert "in_1" in src  # `lambda` is a Python keyword
    assert run_python(src, [2.0, 3.0]) == [6.0]
    with pytest.raises(ValueError):
        _extensions._engine.Program([x], [x * lam])
    with pytest.raises(ValueError):
        _extensions._engine.Program([x], [x]).to_python(module="cupy")


@pytest.mark.skipif(shutil.which("c++") is None, reason="no C++ compiler")
def test_cpp_compiles_and_matches(tmp_path):
    inputs, outs = workload()
    p = _extensions._engine.Program(inputs, outs)
    values = point(inputs)
    vals = ", ".join(repr(v) for v in values)
    main = (
        p.to_cpp(name="f", scalar="double")
        + "\n#include <cstdio>\nint main() {\n"
        + f"    const double in[] = {{{vals}}};\n    double out[{len(outs)}];\n    f(in, out);\n"
        + '    for (double v : out) std::printf("%.17g\\n", v);\n}\n'
    )
    (tmp_path / "f.cpp").write_text(main)
    exe = tmp_path / "f"
    subprocess.run(
        ["c++", "-std=c++17", "-O2", str(tmp_path / "f.cpp"), "-o", str(exe)],
        check=True,
    )
    got = [
        float(line)
        for line in subprocess.run(
            [str(exe)], capture_output=True, text=True, check=True
        ).stdout.split()
    ]
    assert_close(got, p.evaluate(values))
    assert all(math.isfinite(v) for v in got)


def test_nary_cse_reduces_flops_and_keeps_values():
    inputs, outs = workload()
    with_cse = _extensions._engine.Program(inputs, outs)
    without = _extensions._engine.Program(inputs, outs, nary_cse=False)
    assert with_cse.flops()["total"] < without.flops()["total"]
    values = point(inputs)
    assert_close(with_cse.evaluate(values), without.evaluate(values))
