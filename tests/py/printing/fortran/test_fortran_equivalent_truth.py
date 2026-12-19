"""Chaining Fortran binary EQV does not implement n-ary all-equal."""

import shutil
import subprocess

import pytest
import sympy_bela.sympy as s


def test_compiled_nary_equivalent_and_nested_contexts(tmp_path):
    compiler = shutil.which("gfortran")
    if compiler is None:
        pytest.skip("gfortran is not installed")
    variables = s.symbols("b0:6")
    source = [
        "program verify",
        "implicit none",
        "logical :: b0,b1,b2,b3,b4,b5,result",
        "integer :: bits",
    ]
    expected = []
    for arity in range(3, 7):
        args = variables[:arity]
        equivalent = s.Equivalent(*args)
        contexts = [
            (equivalent, lambda equal, first: equal),
            (s.Not(equivalent, evaluate=False), lambda equal, first: not equal),
            (s.And(equivalent, args[0]), lambda equal, first: equal and first),
            (s.Or(equivalent, args[0]), lambda equal, first: equal or first),
            (
                s.Xor(equivalent, args[0], evaluate=False),
                lambda equal, first: equal != first,
            ),
            (s.Equivalent(equivalent, args[0]), lambda equal, first: equal == first),
        ]
        for expression, truth in contexts:
            code = s.fcode(expression, standard=95, source_format="free")
            source.append(f"do bits = 0, {2**arity - 1}")
            source.extend(f"b{i} = btest(bits, {i})" for i in range(arity))
            source.extend([f"result = {code}", "print '(L1)', result", "end do"])
            for bits in range(2**arity):
                values = [bool(bits & (1 << i)) for i in range(arity)]
                expected.append(truth(len(set(values)) == 1, values[0]))
    source.append("end program verify")
    path = tmp_path / "equivalent.f90"
    executable = tmp_path / "equivalent.exe"
    path.write_text("\n".join(source) + "\n")
    subprocess.run(
        [compiler, "-std=f2008", str(path), "-o", str(executable)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    result = subprocess.run(
        [str(executable)], check=True, capture_output=True, text=True, timeout=10
    )
    values = result.stdout.split()
    assert set(values) <= {"T", "F"}
    assert len(values) == len(expected) == 720
    assert [value == "T" for value in values] == expected
