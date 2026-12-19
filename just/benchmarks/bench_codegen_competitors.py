# /// script
# requires-python = ">=3.10"
# dependencies = ["sympy==1.14.0", "mpmath==1.3.0"]
# ///
"""Compare native residual/Jacobian kernels; third-party packages are isolated."""

import argparse
import json
import math
import os
import re
import statistics
import struct
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from just import slots

MODELS = {
    "camera": (7, 2),
    "arm": (3, 3),
    "imu": (10, 3),
    "landmark": (13, 3),
    "pinhole": (11, 2),
}


def residual(name, p, sin, cos, rational, inverse_rotate=None):
    if name == "camera":
        yaw, x, y, z, tx, ty, tz = p
        s, c = sin(yaw), cos(yaw)
        depth = c * z - s * x + tz
        return [520 * (c * x + s * z + tx) / depth - 60, 515 * (y + ty) / depth + 35]
    if name == "arm":
        a, b, c = p
        q = a + b + c
        return [
            4 * cos(a) + 3 * cos(a + b) + 2 * cos(q) - 6,
            4 * sin(a) + 3 * sin(a + b) + 2 * sin(q) - 2,
            q - rational(1, 5),
        ]
    if name == "imu":
        yaw, omega, ax, ay, bg, bx, by, dvx, dvy, dyaw = p
        dt = rational(1, 100)
        turn = dt * (omega - bg)
        mid = yaw + turn * rational(1, 2)
        a, b = ax - bx, ay - by
        return [
            dt * (cos(mid) * a - sin(mid) * b) - dvx,
            dt * (sin(mid) * a + cos(mid) * b) - dvy,
            turn - dyaw,
        ]
    a, b, c, tx, ty, tz, x, y, z, u, v, *rest = p
    sq = a * a + b * b + c * c
    inv = 1 / (1 + sq)
    q = [2 * a * inv, 2 * b * inv, 2 * c * inv]
    qw = (1 - sq) * inv
    d = [x - tx, y - ty, z - tz]
    if inverse_rotate:
        px, py, pz = inverse_rotate(q, qw, d)
    else:

        def cross(t):
            return [
                q[(i + 1) % 3] * t[(i + 2) % 3] - q[(i + 2) % 3] * t[(i + 1) % 3]
                for i in range(3)
            ]

        t = [2 * s for s in cross(d)]
        px, py, pz = [di - qw * ti + ui for di, ti, ui in zip(d, t, cross(t))]
    if name == "landmark":
        w, sigma = rest
        return [(px - u) / sigma, (py - v) / sigma, (pz - w) / sigma]
    return [520 * px / pz - u, 515 * py / pz - v]


def symforce_model(name, n, m, out):
    import symforce

    symforce.set_symbolic_api("symengine")
    from symforce import symbolic as sf
    from symforce.codegen import Codegen, CppConfig
    from symforce.values import Values

    start = time.perf_counter_ns()
    p = sf.Matrix(n, 1).symbolic("p")
    rotate = lambda q, qw, d: sf.Rot3.from_storage([*q, qw]).inverse() * sf.V3(d)
    r = sf.Matrix(residual(name, list(p), sf.sin, sf.cos, sf.Rational, rotate))
    j = r.jacobian(p)
    flat = sf.Matrix([*r, *(j[i, k] for i in range(m) for k in range(n))])
    derivation = time.perf_counter_ns() - start
    Codegen(
        inputs=Values(p=p),
        outputs=Values(out=flat),
        return_key="out",
        config=CppConfig(),
        name="force_kernel",
    ).generate_function(output_dir=out, skip_directory_nesting=True)
    return None, derivation


def casadi_model(name, n, m):
    import casadi as ca

    start = time.perf_counter_ns()
    p = ca.SX.sym("p", n)
    r = ca.vertcat(
        *residual(name, [p[i] for i in range(n)], ca.sin, ca.cos, lambda a, b: a / b)
    )
    j = ca.jacobian(r, p)
    flat = ca.densify(ca.vertcat(r, ca.reshape(j.T, m * n, 1)))
    derivation = time.perf_counter_ns() - start
    f = ca.Function("casadi_kernel", [p], [ca.cse(flat)])
    f.generate("oracle.c", {"with_header": True})
    return f, derivation


def sympy_model(name, n, m, out):
    import sympy as sp

    sp.core.cache.clear_cache()
    start = time.perf_counter_ns()
    p = sp.symbols(f"p0:{n}")
    r = sp.Matrix(residual(name, p, sp.sin, sp.cos, sp.Rational))
    j = r.jacobian(p)
    flat = [*r, *j]
    derivation = time.perf_counter_ns() - start
    replacements, outputs = sp.cse([sp.factor_terms(e) for e in flat])
    code = ["#include <math.h>", "void sympy_point(const double *input, double *out) {"]
    code.extend(
        f"    const double {symbol} = input[{i}];" for i, symbol in enumerate(p)
    )
    code.extend(
        f"    const double {symbol} = {sp.ccode(e)};" for symbol, e in replacements
    )
    code.extend(f"    out[{i}] = {sp.ccode(e)};" for i, e in enumerate(outputs))
    (out / "sympy.c").write_text("\n".join(code + ["}\n"]), encoding="utf-8")
    return None, derivation


def source_ops(path, paired=True):
    """Count arithmetic and math calls in generated scalar assignments only."""
    total = 0
    source = path.read_text().split("void bela_eval_point(")[-1]
    total += (1 if paired else 2) * len(
        re.findall(r"^\s*bela_sincos\(", source, re.MULTILINE)
    )
    # Match across physical line breaks inserted by the C++ formatter.
    for rhs in re.findall(r"(?m)^[ \t]*[^;\n]+ =\s*([^;]+);", source):
        tokens = re.findall(
            r"\w+(?=\()|(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?|[a-zA-Z_]\w*|[^\s]",
            rhs,
        )
        for i, t in enumerate(tokens):
            if t in "+-*/" and not (
                t in "+-"
                and (i == 0 or tokens[i - 1] in "(,+-*/")
                and i + 1 < len(tokens)
                and tokens[i + 1][0] in "0123456789."
            ):
                total += 1
            if t in {"sin", "cos", "pow", "bela_powi", "fma", "sqrt"}:
                total += 1
    return total


def worker(backend, name, out):
    n, m = MODELS[name]
    out.mkdir(parents=True, exist_ok=True)
    os.chdir(out)
    if backend == "force":
        import symforce

        symforce.set_epsilon_to_symbol()
        import symforce.codegen  # Warm imports, not model construction.

        version = symforce.__version__
        build = lambda: symforce_model(name, n, m, out)
    elif backend == "casadi":
        import casadi as ca

        version = ca.__version__
        build = lambda: casadi_model(name, n, m)
    else:
        import sympy as sp

        version = sp.__version__
        build = lambda: sympy_model(name, n, m, out)
    build()
    samples, derivations = [], []
    for _ in range(9):
        start = time.perf_counter_ns()
        f, derivation = build()
        derivations.append(derivation / 1e6)
        samples.append((time.perf_counter_ns() - start) / 1e6)
    if backend == "force":
        ops = source_ops(out / "force_kernel.h")
    elif backend == "casadi":
        # Do not read the generated C or the package source. The public SX
        # instruction metadata excludes constant, input and output bookkeeping.
        ignore = {ca.OP_CONST, ca.OP_INPUT, ca.OP_OUTPUT, ca.OP_PARAMETER}
        ops = sum(f.instruction_id(i) not in ignore for i in range(f.n_instructions()))
    else:
        ops = source_ops(out / "sympy.c")
    (out / "metrics.json").write_text(
        json.dumps(
            {
                "generation_ms": statistics.median(samples),
                "derivation_ms": statistics.median(derivations),
                "ops": ops,
                "version": version,
            }
        ),
        encoding="utf-8",
    )


def sample(name, i):
    def t(k):
        return (i * k % 1021) / 1021

    if name == "camera":
        return [
            0.6 * t(13) - 0.3,
            1.8 * t(31) - 0.9,
            t(43) - 0.5,
            2 + 3 * t(59),
            0.4 * t(61) - 0.2,
            0.5 * t(67) - 0.25,
            0.4 * t(71),
        ]
    if name == "arm":
        return [2 * t(13) - 1, 2 * t(31) - 1, 2 * t(43) - 1]
    if name == "imu":
        return [
            t(13),
            2 * t(31) - 1,
            8 * t(43) - 4,
            8 * t(59) - 4,
            0.1 * t(61),
            0.1 * t(67),
            0.1 * t(71),
            0.1 * t(73),
            0.1 * t(83),
            0.01 * t(89),
        ]
    values = (
        [0.14 * (2 * t(k) - 1) for k in (13, 31, 43)]
        + [0.4 * (2 * t(k) - 1) for k in (47, 53, 59, 61, 67)]
        + [3 + t(71)]
    )
    if name == "landmark":
        return values + [t(73), t(79), 3 + t(83), 0.6 + t(89)]
    return values + [60 * t(73), 60 * t(79)]


def reference_rotation(q, w, d):
    # Independent inverse: form the transpose of the quaternion rotation matrix.
    x, y, z = q
    columns = [
        [1 - 2 * (y * y + z * z), 2 * (x * y + w * z), 2 * (x * z - w * y)],
        [2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x)],
        [2 * (x * z + w * y), 2 * (y * z - w * x), 1 - 2 * (x * x + y * y)],
    ]
    return [sum(a * b for a, b in zip(col, d)) for col in columns]


def stress_samples(name):
    if name == "camera":
        # Camera plane approached with and without depth cancellation.
        for exponent in (8, 16, 24, 30):
            depth = 2.0**-exponent
            yield "boundary", [0, 0.75, -0.25, depth, 0, 0, 0]
            yield "boundary", [0, 0.75, -0.25, 1, 0, 0, -1 + depth]
            yaw = 0.3
            yield (
                "boundary",
                [
                    yaw,
                    0.75,
                    -0.25,
                    1,
                    0,
                    0,
                    0.75 * math.sin(yaw) - math.cos(yaw) + depth,
                ],
            )
        for toward in (-math.inf, math.inf):
            yield "cancellation", [0, math.nextafter(9.0, toward), 0, 78, 0, 0, 0]
    if name in {"pinhole", "landmark"}:
        for exponent in (8, 16, 24, 30):
            depth = 2.0**-exponent
            if name == "pinhole":
                yield "boundary", [0, 0, 0, 0, 0, 0, 0.75, -0.25, depth, 13, 17]
                # a=1 rotates by pi about x; z-tz is negative but pz is positive.
                yield "boundary", [1, 0, 0, 0, 0, 1, 0.75, -0.25, 1 - depth, 13, 17]
                # Non-axis-aligned rotation; construct a point close to its camera plane.
                q = [0.125, -0.25, 0.375]
                sq = sum(x * x for x in q)
                # Recover the third row of the inverse rotation on basis vectors.
                normal = [
                    reference_rotation(
                        [2 * x / (1 + sq) for x in q],
                        (1 - sq) / (1 + sq),
                        [int(i == k) for i in range(3)],
                    )[2]
                    for k in range(3)
                ]
                z = (depth - 0.75 * normal[0] + 0.25 * normal[1]) / normal[2]
                yield "boundary", [*q, 0, 0, 0, 0.75, -0.25, z, 13, 17]
            else:
                yield (
                    "boundary",
                    [
                        0.125,
                        -0.25,
                        0.375,
                        0,
                        0,
                        0,
                        0.75,
                        -0.25,
                        2,
                        0.5,
                        0.5,
                        0.5,
                        depth,
                    ],
                )
        # Chart near a half-turn; close world positions and translations.
        p = [
            1 + 2.0**-24,
            0,
            0,
            1,
            1,
            1,
            1 + 2.0**-24,
            1 - 2.0**-24,
            1 - 2.0**-24,
            1,
            1,
        ]
        yield "cancellation", p if name == "pinhole" else p + [1, 1]


def projection_domain(name, p, mp):
    if name == "camera":
        yaw, x, _, z, _, _, tz = p
        return mp.cos(yaw) * z - mp.sin(yaw) * x + tz
    if name == "pinhole":
        a, b, c, tx, ty, tz, x, y, z, _, _ = p
        sq = a * a + b * b + c * c
        return reference_rotation(
            [2 * a / (1 + sq), 2 * b / (1 + sq), 2 * c / (1 + sq)],
            (1 - sq) / (1 + sq),
            [x - tx, y - ty, z - tz],
        )[2]
    return p[-1] if name == "landmark" else mp.mpf(1)


def check_reference(expected, independent):
    for slot, (a, b) in enumerate(zip(expected, independent, strict=True)):
        if not abs(a - b) <= max(1, abs(a)) * 10**-23:
            raise ValueError(
                f"high-precision finite difference mismatch in slot {slot}: {a} vs {b}"
            )


def high_precision(name, point, mp):
    # These inputs are the actual binary64 values, not their decimal display.
    p = [mp.mpf(x) for x in point]
    if not all(map(mp.isfinite, p)) or not projection_domain(name, p, mp) > 0:
        raise ValueError(f"{name}: out-of-domain benchmark input {point}")

    def calc(p):
        return residual(
            name, p, mp.sin, mp.cos, lambda a, b: mp.mpf(a) / b, reference_rotation
        )

    values = calc(p)
    complex_columns, fd_columns = [], []
    step, h = mp.mpf(2) ** -110, mp.mpf(2) ** -70
    for k in range(len(p)):
        probe = p.copy()
        probe[k] += mp.j * step
        complex_columns.append([mp.im(v) / step for v in calc(probe)])
        stencil = []
        for offset in (-2, -1, 1, 2):
            probe[k] = p[k] + offset * h
            if not projection_domain(name, probe, mp) > 0:
                raise ValueError("finite difference leaves projection domain")
            stencil.append(calc(probe))
        fd_columns.append(
            [(a - d + 8 * (c - b)) / (12 * h) for a, b, c, d in zip(*stencil)]
        )
    jac = [x for row in zip(*complex_columns) for x in row]
    check_reference(jac, [x for row in zip(*fd_columns) for x in row])
    if name in {"pinhole", "landmark"}:
        # The rational models admit exact verification of values for which
        # reference roundoff might masquerade as a tiny nonzero. Do not apply
        # an absolute zero cutoff to the binary64 kernel outputs.
        tiny = mp.mpf("1e-50")
        candidates = [i for i, v in enumerate(values + jac) if 0 < abs(v) < tiny]
        if candidates:
            import sympy as sp

            exact = [sp.Rational(x) for x in point]
            delta = sp.Dummy("delta")
            for slot in candidates:
                if slot < len(values):
                    r = residual(
                        name, exact, sp.sin, sp.cos, sp.Rational, reference_rotation
                    )
                    value = r[slot]
                    target, index = values, slot
                else:
                    index = slot - len(values)
                    row, col = divmod(index, len(p))
                    probe = exact.copy()
                    probe[col] += delta
                    r = residual(
                        name, probe, sp.sin, sp.cos, sp.Rational, reference_rotation
                    )
                    value = sp.diff(r[row], delta).subs(delta, 0)
                    target = jac
                num, den = value.as_numer_denom()
                target[index] = mp.mpf(int(num)) / int(den)
    return values + jac


def write_samples(name, out):
    import mpmath as mp

    points = [("nominal", sample(name, i)) for i in range(1024)] + list(
        stress_samples(name)
    )
    expected = []
    with mp.workdps(100), (out / "points.bin").open("wb") as f:
        for group, p in points:
            expected.append([float(x) for x in high_precision(name, p, mp)])
            f.write(struct.pack(f"={len(p)}d", *p))
    return points, expected


def ulp_error(value, reference):
    # Number of adjacent binary64 values between the result and reference.
    # Both encodings of zero have rank zero.
    def rank(x):
        magnitude = struct.unpack("=Q", struct.pack("=d", abs(x)))[0]
        return -magnitude if x < 0 else magnitude

    return abs(rank(value) - rank(reference))


def validate(name, backend, points, expected, actual):
    errors = {}
    for i, ((group, point), ref, row) in enumerate(
        zip(points, expected, actual, strict=True)
    ):
        for slot, (a, b) in enumerate(zip(row, ref, strict=True)):
            # Stress points deliberately lose digits. Record ULPs without clipping,
            # but reject non-finites and gross errors even near the camera plane.
            tolerance = 3e-6 if group == "boundary" else 3e-10
            if not (
                math.isfinite(a)
                and math.isfinite(b)
                and abs(a - b) <= tolerance * max(1, abs(b))
            ):
                raise ValueError(
                    f"{name}/{backend} {group} sample {i}, input {point}, slot {slot}: {a} vs {b}"
                )
            errors.setdefault(group, []).append(ulp_error(a, b))
    errors["all"] = [x for group in errors.values() for x in group]
    return {
        group: {"max_ulp": max(values), "median_ulp": statistics.median(values)}
        for group, values in errors.items()
    }


def check_nominal_agreement(name, backend, points, expected, casadi, actual):
    """Preserve the previous nominal backend and absolute accuracy gates."""
    residuals = MODELS[name][1]
    for i, ((group, point), exact, oracle, row) in enumerate(
        zip(points, expected, casadi, actual, strict=True)
    ):
        if group != "nominal":
            continue
        for slot, (a, b, c) in enumerate(zip(row, oracle, exact, strict=True)):
            if not (
                abs(a - b) <= 3e-10 * max(1, abs(b))
                and abs(a - c) < (1e-9 if slot < residuals else 4e-6)
            ):
                raise ValueError(
                    f"{name}/{backend} nominal sample {i}, input {point}, slot {slot}: "
                    f"{a} vs CasADi {b}, independent {c}"
                )


def check_centering_regression(points, expected, actual):
    for (group, point), ref, row in zip(points, expected, actual, strict=True):
        if group == "cancellation" and ulp_error(row[0], ref[0]) > 4:
            raise ValueError(
                f"bela camera centering lost the residual at {point}: {row[0]} vs {ref[0]}"
            )


def measure(args):
    script = Path(__file__).resolve()
    cc, cxx = os.environ.get("CC", "clang"), os.environ.get("CXX", "clang++")
    flags = ["-O3", "-ffp-contract=off"]
    driver = script.with_name("codegen_competitors_driver.cc")
    summary = {}
    for name in args.only:
        n, m = MODELS[name]
        out = (args.output / name).resolve()
        out.mkdir(parents=True, exist_ok=True)
        print(f"=== {name} ===", flush=True)
        sympy_bela = json.loads(
            subprocess.check_output(
                [args.generator.resolve(), out, name, "--metrics-json"], text=True
            )
        )
        metrics = {"bela": sympy_bela}
        subprocess.run(
            [sys.executable, script, "--worker", "sympy", name, out / "sympy"],
            check=True,
        )
        metrics["SymPy"] = json.loads(
            (out / "sympy/metrics.json").read_text(encoding="utf-8")
        )
        for backend, label, python in [
            ("force", "SymForce", args.force_python),
            ("casadi", "CasADi", args.casadi_python),
        ]:
            subprocess.run(
                [python.absolute(), script, "--worker", backend, name, out / backend],
                check=True,
            )
            metrics[label] = json.loads(
                (out / backend / "metrics.json").read_text(encoding="utf-8")
            )
        preprocessed = subprocess.check_output(
            [cc, "-dM", "-E", "sympy_bela.c"], cwd=out, text=True
        )
        sympy_bela["ops"] = source_ops(
            out / "sympy_bela.c", "#define BELA_NATIVE_SINCOS 1" in preprocessed
        )
        for src, obj in [
            ("sympy_bela.c", "sympy_bela.o"),
            ("sympy/sympy.c", "sympy.o"),
            ("casadi/oracle.c", "oracle.o"),
        ]:
            subprocess.run(
                [cc, *flags, "-std=c99", "-c", src, "-o", obj], cwd=out, check=True
            )
        points, expected = write_samples(name, out)
        (out / "reference.json").write_text(
            json.dumps(
                [
                    {"group": group, "input": p, "reference": ref}
                    for (group, p), ref in zip(points, expected, strict=True)
                ]
            ),
            encoding="utf-8",
        )
        binary = out / "bench.exe"
        subprocess.run(
            [
                cxx,
                *flags,
                "-std=c++17",
                "-I",
                out,
                "-I",
                args.eigen.resolve(),
                f"-DBENCH_INPUTS={n}",
                f"-DBENCH_RESIDUALS={m}",
                driver,
                "sympy_bela.o",
                "sympy.o",
                "oracle.o",
                "-o",
                binary,
            ],
            cwd=out,
            check=True,
        )
        runtime = subprocess.check_output(
            [binary, str(len(points))], cwd=out, text=True
        )
        timings = [line.split() for line in runtime.splitlines()]
        if sorted(row[0] for row in timings) != sorted(metrics):
            raise ValueError(
                f"{name}: expected timings for {list(metrics)}, got {timings}"
            )
        layout = f"={m * (n + 1)}d"
        results = {
            backend: list(
                struct.iter_unpack(layout, (out / f"{backend}.bin").read_bytes())
            )
            for backend in metrics
        }
        for backend, median, low, high in timings:
            actual = results[backend]
            check_nominal_agreement(
                name, backend, points, expected, results["CasADi"], actual
            )
            if name == "camera" and backend == "bela":
                check_centering_regression(points, expected, actual)
            metrics[backend].update(
                ns_per_point=float(median),
                min_ns=float(low),
                max_ns=float(high),
                accuracy=validate(name, backend, points, expected, actual),
            )
        summary[name] = {"points": len(points), "backends": metrics}
        (out / "results.json").write_text(
            json.dumps(summary[name], indent=2, allow_nan=False), encoding="utf-8"
        )
        print(json.dumps(summary[name], allow_nan=False), flush=True)
    (args.output / "results.json").write_text(
        json.dumps(summary, indent=2, allow_nan=False), encoding="utf-8"
    )


def main():
    python = "Scripts/python.exe" if os.name == "nt" else "bin/python"
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("generator", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument(
        "--force-python", type=Path, default=Path("target/symforce-venv") / python
    )
    p.add_argument(
        "--casadi-python", type=Path, default=Path("target/casadi-venv") / python
    )
    p.add_argument(
        "--eigen", type=Path, required=True, help="directory containing Eigen/Core"
    )
    p.add_argument("--only", nargs="+", choices=MODELS, default=list(MODELS))
    args = p.parse_args()
    if os.name == "nt" and not args.generator.suffix:
        args.generator = args.generator.with_suffix(".exe")
    with slots.allot(1, "Compare Jacobian code generators"):
        measure(args)


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--worker":
        worker(sys.argv[2], sys.argv[3], Path(sys.argv[4]).resolve())
    else:
        main()
