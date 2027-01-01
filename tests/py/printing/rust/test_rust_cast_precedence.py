"""Compile emitted Rust: cast wrappers must not erase arithmetic grouping."""

import math
import os
import shutil
import subprocess

import pytest
import sympy_bela.sympy as s


def original_expression():
    x, y, modulus = s.symbols("x y modulus")
    return (2 ** (2.0 * s.ceiling(-y + s.log(x) / s.log(2.0) + 4)) + 0.5) / (
        3 * modulus**2
    )


def test_original_master_parenthesize_typecast():
    assert (
        s.rust_code(original_expression())
        == "(1_f64/3.0)*(0.5 + (2.0*(-y + 1.44269504088896*x.ln()).ceil() + 8.0).exp2())*modulus.powi(-2)"
    )


def cases(group):
    x, y, z = s.symbols("x y z", real=True, integer=False)
    m, n = s.symbols("m n", integer=True)
    if group == "transparent":
        return [
            (
                original_expression(),
                lambda x, y, z, m, n, modulus: (
                    (2 ** (2 * math.ceil(-y + math.log2(x) + 4)) + 0.5)
                    / (3 * modulus**2)
                ),
            ),
            ((x + s.S.Half) * y, lambda x, y, z, m, n, modulus: (x + 0.5) * y),
            ((x + y) * z, lambda x, y, z, m, n, modulus: (x + y) * z),
            (s.Float(1.5) * (x - y), lambda x, y, z, m, n, modulus: 1.5 * (x - y)),
        ]
    if group == "float_method":
        t = s.Symbol("x")
        return [
            (s.sqrt(t + 1) - 1, lambda x, *_: math.sqrt(x + 1) - 1),
            (3 * s.sqrt(t + 1), lambda x, *_: 3 * math.sqrt(x + 1)),
        ]
    return [
        ((m + n) * x, lambda x, y, z, m, n, modulus: (m + n) * x),
        (m * n + x, lambda x, y, z, m, n, modulus: m * n + x),
        (s.Lt(m + n, x), lambda x, y, z, m, n, modulus: m + n < x),
        (s.Eq(m * n, x, evaluate=False), lambda x, y, z, m, n, modulus: m * n == x),
    ]


@pytest.mark.parametrize("group", ["transparent", "explicit", "float_method"])
def test_compiled_casts_preserve_independent_values(tmp_path, group):
    compiler = shutil.which("rustc")
    assert compiler, "the project's Rust compiler is required for this certificate"
    points = [
        (4.0, 1.5, 2.0, 2, 3, 4.0),
        (3.0, -0.25, -2.0, -2, 3, 5.0),
        (6.0, 1.5, 0.5, 2, 3, 2.0),
    ]
    lines = ["fn main() {"]
    expected = []
    for point in points:
        lines.append("{")
        for name, value in zip(["x", "y", "z", "m", "n", "modulus"], point):
            kind = "i32" if name in {"m", "n"} else "f64"
            lines.append(f"let {name}: {kind} = {value!r};")
        for expression, evaluate in cases(group):
            value = evaluate(*point)
            expected.append(value)
            formatter = "{}" if isinstance(value, bool) else "{:.17e}"
            lines.append(f'println!("{formatter}", {s.rust_code(expression)});')
        lines.append("}")
    lines.append("}")
    source = tmp_path / "verify.rs"
    executable = tmp_path / ("verify.exe" if os.name == "nt" else "verify")
    source.write_text("\n".join(lines) + "\n")
    result = subprocess.run(
        [
            compiler,
            "--edition=2021",
            "-C",
            "codegen-units=1",
            str(source),
            "-o",
            str(executable),
        ],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    rows = subprocess.check_output(
        [str(executable)], text=True, timeout=10
    ).splitlines()
    assert len(rows) == len(expected)
    for row, value in zip(rows, expected):
        if isinstance(value, bool):
            assert row == str(value).lower()
        else:
            assert math.isclose(float(row), value, rel_tol=2e-14, abs_tol=2e-14)
