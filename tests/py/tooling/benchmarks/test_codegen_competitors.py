"""Audit the independent reference and compiled-kernel comparison gates."""

import math

import mpmath as mp
import pytest

from just.benchmarks import bench_codegen_competitors as bench


@pytest.mark.parametrize("name", bench.MODELS)
def test_reference_and_validation_reject_mutations(name):
    points = [("nominal", bench.sample(name, 93)), *bench.stress_samples(name)]
    for group, point in points:
        with mp.workdps(100):
            ref = bench.high_precision(name, point, mp)
            jac = ref[bench.MODELS[name][1] :]
            index = max(range(len(jac)), key=lambda i: abs(jac[i]))
            wrong = jac.copy()
            wrong[index] *= -1
            with pytest.raises(ValueError, match="finite difference mismatch"):
                bench.check_reference(jac, wrong)
        row = [float(x) for x in ref]
        assert bench.validate(name, "test", [(group, point)], [row], [row])["all"] == {
            "max_ulp": 0,
            "median_ulp": 0,
        }
        for slot, value in (
            (0, math.nan),
            (0, row[0] + max(1, abs(row[0]))),
            (len(row) - len(jac) + index, float(wrong[index])),
        ):
            mutated = row.copy()
            mutated[slot] = value
            with pytest.raises(ValueError, match=f"{group} sample 0"):
                bench.validate(name, "test", [(group, point)], [row], [mutated])


@pytest.mark.parametrize(
    "name, point", [("camera", [0] * 7), ("pinhole", [0] * 11), ("landmark", [0] * 13)]
)
def test_excluded_boundary(name, point):
    with pytest.raises(ValueError, match="out-of-domain"):
        bench.high_precision(name, point, mp)


def test_ulp_distance():
    assert bench.ulp_error(-0.0, 0.0) == 0
    assert bench.ulp_error(math.nextafter(1, 0), 1) == 1
    assert bench.ulp_error(math.nextafter(1, 2), 1) == 1
    assert bench.ulp_error(math.ulp(0), -math.ulp(0)) == 2


def test_rational_reference_preserves_an_exact_zero():
    with mp.workdps(100):
        ref = bench.high_precision("pinhole", bench.sample("pinhole", 0), mp)
    # At this sample the horizontal derivative w.r.t. x/tx vanishes:
    # the corresponding camera-space translation follows the viewing ray.
    assert ref[7] == ref[10] == 0


def test_centering_gate_rejects_cancellation_in_compiled_outputs():
    points = [
        (group, point)
        for group, point in bench.stress_samples("camera")
        if group == "cancellation"
    ]
    assert points
    with mp.workdps(100):
        refs = [
            [float(x) for x in bench.high_precision("camera", point, mp)]
            for _, point in points
        ]
    assert any(ref[0] != 0.0 for ref in refs)
    bench.check_centering_regression(points, refs, refs)
    for i, ref in enumerate(refs):
        if ref[0] != 0.0:
            rows = [r.copy() for r in refs]
            rows[i][0] = 0.0
            with pytest.raises(ValueError, match="centering lost the residual"):
                bench.check_centering_regression(points, refs, rows)


@pytest.mark.parametrize("mutation", [None, "absolute", "backend", "jacobian"])
def test_measure_retains_nominal_gates(monkeypatch, tmp_path, mutation):
    import json
    import struct
    from types import SimpleNamespace

    point = bench.sample("camera", 93)
    with mp.workdps(100):
        reference = [float(v) for v in bench.high_precision("camera", point, mp)]
    rows = {key: reference.copy() for key in ("bela", "SymPy", "SymForce", "CasADi")}
    if mutation == "absolute":
        rows["bela"][0] += 2e-9
    elif mutation == "backend":
        # Each residual passes the independent absolute limit, but the
        # two backends straddle zero outside the agreement tolerance.
        reference[0] = 0.0
        for row in rows.values():
            row[0] = 0.0
        rows["bela"][0] = 2e-10
        rows["CasADi"][0] = -2e-10
    elif mutation == "jacobian":
        # A large nominal reference can pass the relative gate while failing
        # the retained 4e-6 absolute Jacobian bound.
        reference[2] = 1e6
        for row in rows.values():
            row[2] = 1e6
        rows["bela"][2] += 5e-6

    def run(cmd, **kwargs):
        if "--worker" in cmd:
            out = cmd[-1]
            out.mkdir()
            (out / "metrics.json").write_text("{}", encoding="utf-8")

    def output(cmd, **kwargs):
        if "--metrics-json" in cmd:
            (cmd[1] / "sympy_bela.c").write_text("", encoding="utf-8")
            return "{}"
        if "-E" in cmd:
            return ""
        for backend, row in rows.items():
            (kwargs["cwd"] / f"{backend}.bin").write_bytes(struct.pack("=16d", *row))
        return "\n".join(f"{backend} 1 1 1" for backend in rows)

    monkeypatch.setattr(bench.subprocess, "run", run)
    monkeypatch.setattr(bench.subprocess, "check_output", output)
    monkeypatch.setattr(
        bench, "write_samples", lambda *_: ([("nominal", point)], [reference])
    )
    args = SimpleNamespace(
        only=["camera"],
        output=tmp_path,
        generator=tmp_path,
        eigen=tmp_path,
        force_python=tmp_path,
        casadi_python=tmp_path,
    )
    if mutation is None:
        bench.measure(args)
        assert (
            json.loads((tmp_path / "results.json").read_text())["camera"]["points"] == 1
        )
    else:
        with pytest.raises(ValueError, match="camera/bela nominal sample 0"):
            bench.measure(args)
