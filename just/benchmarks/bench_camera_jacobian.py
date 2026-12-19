# /// script
# dependencies = ["sympy==1.14.0"]
# ///
"""Generate, verify and time C and Rust residual/Jacobian kernels."""

import argparse
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

import sympy as sp

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from just import slots


def model(workload):
    if workload == "camera":
        inputs = sp.symbols("yaw x y z tx ty tz")
        yaw, x, y, z, tx, ty, tz = inputs
        horizontal = sp.cos(yaw) * x + sp.sin(yaw) * z + tx
        depth = sp.cos(yaw) * z - sp.sin(yaw) * x + tz
        residual = [520 * horizontal / depth - 60, 515 * (y + ty) / depth + 35]
    elif workload == "arm":
        inputs = sp.symbols("q1 q2 q3")
        a, b, c = inputs
        residual = [
            4 * sp.cos(a) + 3 * sp.cos(a + b) + 2 * sp.cos(a + b + c) - 6,
            4 * sp.sin(a) + 3 * sp.sin(a + b) + 2 * sp.sin(a + b + c) - 2,
            a + b + c - sp.Rational(1, 5),
        ]
    else:
        inputs = sp.symbols("yaw omega ax ay bg bx by dvx dvy dyaw")
        yaw, omega, ax, ay, bg, bx, by, dvx, dvy, dyaw = inputs
        dt = sp.Rational(1, 100)
        turn = dt * (omega - bg)
        mid = yaw + turn / 2
        a, b = ax - bx, ay - by
        residual = [
            dt * (sp.cos(mid) * a - sp.sin(mid) * b) - dvx,
            dt * (sp.sin(mid) * a + sp.cos(mid) * b) - dvy,
            turn - dyaw,
        ]
    return inputs, sp.Matrix(residual)


def sympy_source(workload="camera"):
    inputs, residual = model(workload)
    roots = [sp.factor_terms(e) for e in [*residual, *residual.jacobian(inputs)]]
    replacements, outputs = sp.cse(roots)
    code = [
        "#include <math.h>",
        "#pragma STDC FP_CONTRACT OFF",
        "void sympy_point(const double *input, double *out) {",
    ]
    code.extend(
        f"    const double {symbol} = input[{i}];" for i, symbol in enumerate(inputs)
    )
    code.extend(
        f"    const double {symbol} = {sp.ccode(e)};" for symbol, e in replacements
    )
    code.extend(f"    out[{i}] = {sp.ccode(e)};" for i, e in enumerate(outputs))
    return "\n".join(code + ["}\n"])


def operation_count(source, *, paired):
    """Static source count; count a paired trig call as one, not two."""
    count = 0
    for line in source.splitlines():
        line = line.strip()
        if line.startswith("bela_sincos(") or ".sin_cos()" in line:
            count += 1 if paired else 2
            continue
        if not line.startswith(("const double ", "let ", "out[")) or " = " not in line:
            continue
        rhs = line.split(" = ", 1)[1]
        # Ignore signs in literals (including scientific notation). Count
        # binary +, -, *, /, and unary negation of a register/symbol.
        tokens = re.findall(
            r"0x[0-9a-f]+|[a-zA-Z_]\w*|(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?|[^\s]",
            rhs,
        )
        for i, token in enumerate(tokens):
            if token not in "+-*/":
                continue
            if (
                token in "+-"
                and (i == 0 or tokens[i - 1] in ("(", ",", "+", "-", "*", "/"))
                and i + 1 < len(tokens)
                and tokens[i + 1][0] in "0123456789."
            ):
                continue
            count += 1
        count += len(
            re.findall(
                r"\b(?:fma|mul_add|pow|powf|powi|bela_powi|sin|cos|tan|exp|log|log1p|expm1|ln|ln_1p|exp_m1)\(",
                rhs,
            )
        )
    return count


DRIVER = r"""
use std::{hint::black_box, time::Instant};
mod generated { include!("sympy_bela.rs"); }
unsafe extern "C" {
    fn sympy_point(input: *const f64, out: *mut f64);
    fn bela_eval_point(input: *const f64, out: *mut f64);
}
#[inline(never)]
unsafe extern "C" fn rust_point(input: *const f64, out: *mut f64) {
    generated::bela_eval_point(
        unsafe { std::slice::from_raw_parts(input, N) },
        unsafe { std::slice::from_raw_parts_mut(out, K) },
    );
}

type Kernel = unsafe extern "C" fn(*const f64, *mut f64);
fn eval(f: Kernel, p: &[f64; N], out: &mut [f64; K]) {
    unsafe { f(p.as_ptr(), out.as_mut_ptr()) };
}
__RESIDUAL__
fn main() {
    let kernels: [(&str, Kernel); 3] = [("SymPy C", sympy_point),
        ("bela C", bela_eval_point), ("bela Rust", rust_point)];
    let points: Vec<_> = (0..1024).map(|i| {
        let t = |k| ((i*k)%1021) as f64 / 1021.;
        __SAMPLES__
    }).collect();
    let mut out = [0.; K];
    let mut max_delta: f64 = 0.;
    let mut max_fd: f64 = 0.;
    for p in &points {
        let r = residual(*p);
        let mut reference = [0.; K];
        eval(sympy_point, p, &mut reference);
        let mut finite_differences = [[0.; N]; M];
        for j in 0..N {
            let (mut plus, mut minus) = (*p, *p);
            let h = 1e-5;
            plus[j] += h;
            minus[j] -= h;
            let (plus, minus) = (residual(plus), residual(minus));
            for k in 0..M {
                finite_differences[k][j] = (plus[k] - minus[k]) / (2.*h);
            }
        }
        for (name, f) in kernels {
            eval(f, p, &mut out);
            for (a, b) in out.into_iter().zip(reference).chain(out[..M].iter().copied().zip(r)) {
                let delta = (a-b).abs();
                max_delta = max_delta.max(delta);
                assert!(delta <= 1e-10, "{name}: backend mismatch: {a} vs {b}");
            }
            for (i, fd) in finite_differences.into_iter().flatten().enumerate() {
                let delta = (fd - out[M+i]).abs();
                max_fd = max_fd.max(delta);
                assert!(delta < 2e-6, "{name}: derivative {i}: {delta}");
            }
        }
    }
    println!("1024 points checked: max backend/residual delta={max_delta:.3e}; max finite-difference delta={max_fd:.3e}");
    let mut times = [[0.; 9]; 3];
    for round in 0..10 {
        // Rotate the order; the first round warms all three kernels.
        for k in 0..3 {
            let idx = (k+round)%3;
            let f = black_box(kernels[idx].1);
            let start = Instant::now();
            for _ in 0..512 {
                for p in &points {
                    eval(f, black_box(p), black_box(&mut out));
                    black_box(&out);
                }
            }
            if round > 0 {
                times[idx][round-1] = start.elapsed().as_secs_f64()*1e9/(512*points.len()) as f64;
            }
        }
    }
    for ((name, _), values) in kernels.into_iter().zip(&mut times) {
        values.sort_by(f64::total_cmp);
        println!("{name}: {:.2} ns/point (range {:.2}–{:.2})", values[4], values[0], values[8]);
    }
}
"""


ORACLES = {
    "camera": (
        7,
        2,
        r"""fn residual([yaw, x, y, z, tx, ty, tz]: [f64; 7]) -> [f64; 2] {
    let (s, c) = yaw.sin_cos();
    let depth = c*z - s*x + tz;
    [520. * (c*x+s*z+tx) / depth - 60., 515. * (y+ty) / depth + 35.]
}""",
        "[0.6*t(13)-0.3, 1.8*t(31)-0.9, t(43)-0.5, 2.+3.*t(59),          0.4*t(61)-0.2, 0.5*t(67)-0.25, 0.4*t(71)]",
    ),
    "arm": (
        3,
        3,
        r"""fn residual([a,b,c]: [f64; 3]) -> [f64; 3] {
        let (p,q) = ((a+b), (a+b+c));
        [4.*a.cos()+3.*p.cos()+2.*q.cos()-6.,
         4.*a.sin()+3.*p.sin()+2.*q.sin()-2., q-0.2]
    }""",
        "[2.*t(13)-1., 2.*t(31)-1., 2.*t(43)-1.]",
    ),
    "imu": (
        10,
        3,
        r"""fn residual([yaw,w,ax,ay,bg,bx,by,dvx,dvy,dyaw]: [f64; 10]) -> [f64; 3] {
        let turn = 0.01*(w-bg);
        let (s,c) = (yaw+0.5*turn).sin_cos();
        [0.01*(c*(ax-bx)-s*(ay-by))-dvx,
         0.01*(s*(ax-bx)+c*(ay-by))-dvy, turn-dyaw]
    }""",
        "[t(13), 2.*t(31)-1., 8.*t(43)-4., 8.*t(59)-4., 0.1*t(61), 0.1*t(67), 0.1*t(71), 0.1*t(73), 0.1*t(83), 0.01*t(89)]",
    ),
}


def driver(workload):
    n, m, residual, samples = ORACLES[workload]
    return (
        f"const N: usize = {n}; const M: usize = {m}; const K: usize = M*(N+1);\n"
        + DRIVER.replace("__RESIDUAL__", residual).replace("__SAMPLES__", samples)
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "generator", type=Path, help="path to built camera_jacobian example"
    )
    parser.add_argument("out", type=Path, help="scratch/output directory")
    parser.add_argument(
        "--stability", action="store_true", help="sample stability before final CSE"
    )
    parser.add_argument(
        "--portable-c", action="store_true", help="force separate C sin/cos calls"
    )
    parser.add_argument(
        "--ordered", action="store_true", help="use the original camera pipeline"
    )
    parser.add_argument("--workload", choices=(*ORACLES, "all"), default="camera")
    args = parser.parse_args()
    if (args.stability or args.ordered) and args.workload != "camera":
        parser.error("--ordered and --stability are for the original camera pipeline")
    if os.name == "nt" and not args.generator.suffix:
        args.generator = args.generator.with_suffix(".exe")
    args.out.mkdir(parents=True, exist_ok=True)
    candidates = ("cl", "clang", "gcc") if os.name == "nt" else ("cc", "clang", "gcc")
    cc = os.environ.get("CC") or next((c for c in candidates if shutil.which(c)), None)
    if cc is None:
        parser.error("no C compiler found; set CC")
    rustc = os.environ.get("RUSTC", "rustc")
    msvc = Path(cc).stem.lower() in ("cl", "clang-cl")
    print(platform.platform(), "SymPy", sp.__version__, flush=True)
    cc_version = subprocess.run(
        [cc, "/?" if msvc else "--version"],
        capture_output=True,
        text=True,
        check=not msvc,
    )
    cc_banner = cc_version.stderr if msvc and cc_version.stderr else cc_version.stdout
    print(cc_banner.strip().splitlines()[0], flush=True)
    print(
        subprocess.check_output([rustc, "--version"], text=True).splitlines()[0],
        flush=True,
    )
    runs = (
        [
            argparse.Namespace(**(vars(args) | {"workload": w, "out": args.out / w}))
            for w in ORACLES
        ]
        if args.workload == "all"
        else [args]
    )
    with slots.allot(1, "Generate and compile C Jacobian kernels"):
        for run in runs:
            print(f"=== {run.workload}: generation ===", flush=True)
            run.out.mkdir(parents=True, exist_ok=True)
            generate(run)
            compile_c(run, cc, msvc)
    compile_rust_and_measure(runs, rustc)


def generate(args):
    subprocess.run(
        [
            args.generator.resolve(),
            args.out,
            "--stability"
            if args.stability
            else "--ordered"
            if args.ordered
            else args.workload,
        ],
        check=True,
    )
    code = sympy_source(args.workload)
    samples = []
    for _ in range(9):
        sp.core.cache.clear_cache()
        start = time.perf_counter()
        sympy_source(args.workload)
        samples.append((time.perf_counter() - start) * 1000)
    print(f"SymPy generation (C): {statistics.median(samples):.3f} ms", flush=True)
    (args.out / "sympy.c").write_text(code)
    (args.out / "driver.rs").write_text(driver(args.workload), encoding="utf-8")


def compile_c(args, cc, msvc):
    pairs = False
    if msvc:
        flags = ["/nologo", "/O2", "/std:c11", "/fp:strict", "/c"]
        for name in ("sympy", "sympy_bela"):
            subprocess.run(
                [cc, *flags, f"{name}.c", f"/Fo{name}.o"], cwd=args.out, check=True
            )
    else:
        flags = ["-O3", "-std=c99", "-ffp-contract=off"]
        if args.portable_c:
            flags += ["-DBELA_PORTABLE_SINCOS"]
        for name in ("sympy", "sympy_bela"):
            subprocess.run(
                [cc, *flags, "-c", f"{name}.c", "-o", f"{name}.o"],
                cwd=args.out,
                check=True,
            )
        cc_defines = subprocess.check_output(
            [cc, *flags, "-dM", "-E", "sympy_bela.c"], cwd=args.out, text=True
        )
        pairs = re.search(r"#define BELA_NATIVE_SINCOS 1\b", cc_defines) is not None
    for name in ("sympy.c", "sympy_bela.c", "sympy_bela.rs"):
        code = (args.out / name).read_text()
        paired = pairs or name.endswith(".rs")
        print(
            f"{name}: {operation_count(code, paired=paired)} source operations",
            flush=True,
        )


def compile_rust_and_measure(runs, rustc):
    for args in runs:
        with slots.build_allot(1, "Compile Jacobian kernel") as (n, _):
            subprocess.run(
                [
                    rustc,
                    "--edition=2024",
                    "-O",
                    "driver.rs",
                    "-C",
                    "link-arg=sympy.o",
                    "-C",
                    "link-arg=sympy_bela.o",
                    "-o",
                    "bench.exe",
                ],
                env=slots.environment(n),
                cwd=args.out,
                check=True,
            )
    with slots.allot(1, "Measure Jacobian kernels"):
        for args in runs:
            print(f"=== {args.workload}: runtime ===", flush=True)
            subprocess.run([args.out.resolve() / "bench.exe"], check=True)


if __name__ == "__main__":
    main()
