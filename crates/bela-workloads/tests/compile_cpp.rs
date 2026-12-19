//! Compile generated C++ for the workload Jacobian and check its output.
//!
//! The compiled code must match `Program::evaluate` exactly (same operations
//! in the same order; FMA contraction and builtins such as `sincos` are
//! disabled, since they round differently), and the program must match
//! direct evaluation of the expressions up to rounding: lowering reorders
//! sums and turns `x * y**-1` into `x / y`. Skipped (with a message) when no
//! C++ compiler is available.

use std::path::PathBuf;
use std::process::Command;

use bela_codegen::JacobianMode;
use bela_codegen::jacobian;
use bela_codegen::{CppOptions, Program, to_cpp};
use bela_core::eval::evaluate;
use bela_core::{Context, Node};
use bela_workloads::kinematic::build;

fn compiler() -> Option<String> {
    let cxx = std::env::var("CXX").unwrap_or_else(|_| {
        if cfg!(windows) {
            "cl".into()
        } else {
            "c++".into()
        }
    });
    let probe = if cxx.ends_with("cl") {
        Command::new(&cxx).output()
    } else {
        Command::new(&cxx).arg("--version").output()
    };
    probe.ok().map(|_| cxx)
}

fn out_dir() -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("compile_cpp");
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(scalar: Option<&str>) {
    let Some(cxx) = compiler() else {
        eprintln!("skipping: no C++ compiler (set CXX)");
        return;
    };
    let c = Context::new();
    let (inputs, outputs) = build(&c, 11, 2);
    let jac: Vec<_> = jacobian(&outputs, &inputs, JacobianMode::Reverse)
        .unwrap()
        .into_iter()
        .flatten()
        .collect();
    let all: Vec<_> = outputs.iter().cloned().chain(jac).collect();
    let prog = Program::new(&inputs, &all).unwrap();
    let opts = CppOptions {
        function_name: "kinematic".into(),
        scalar: scalar.map(String::from),
    };
    let values: Vec<f64> = (0..inputs.len()).map(|i| 0.3 + 0.07 * i as f64).collect();

    let instantiate = if scalar.is_none() {
        "kinematic<double>"
    } else {
        "kinematic"
    };
    let vals: Vec<String> = values.iter().map(|v| format!("{v:?}")).collect();
    let main = format!(
        "{}\n#include <cstdio>\nint main() {{\n    const double in[] = {{{}}};\n    double out[{}];\n    {instantiate}(in, out);\n    for (double v : out) std::printf(\"%.17g\\n\", v);\n}}\n",
        to_cpp(&prog, &opts),
        vals.join(", "),
        all.len()
    );
    let tag = scalar.unwrap_or("template");
    let dir = out_dir();
    let src = dir.join(format!("kinematic_{tag}.cpp"));
    let exe = dir.join(format!("kinematic_{tag}{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&src, main).unwrap();
    let status = if cxx.ends_with("cl") {
        Command::new(&cxx)
            .args(["/nologo", "/O1", "/fp:strict", "/EHsc", "/W3", "/WX"])
            .arg(&src)
            .arg(format!("/Fe{}", exe.display()))
            .current_dir(&dir)
            .status()
    } else {
        Command::new(&cxx)
            .args([
                "-std=c++17",
                "-O1",
                "-ffp-contract=off",
                "-fno-builtin",
                "-Wall",
                "-Wextra",
                "-Werror",
            ])
            .arg(&src)
            .arg("-o")
            .arg(&exe)
            .status()
    }
    .unwrap();
    assert!(status.success(), "compiling {}", src.display());
    let out = Command::new(&exe).output().unwrap();
    assert!(out.status.success());
    let got: Vec<f64> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| l.parse().unwrap())
        .collect();

    let interpreted = prog.evaluate(&values);
    assert_eq!(
        got, interpreted,
        "compiled code differs from Program::evaluate"
    );

    let direct = evaluate(&all, &|s| {
        inputs
            .iter()
            .position(|x| matches!(x.node(), Node::Symbol(t) if t == s))
            .map(|i| values[i])
    })
    .unwrap();
    for (i, (g, w)) in got.iter().zip(&direct).enumerate() {
        assert!(
            (g - w).abs() <= 1e-8 * w.abs().max(1.0),
            "output {i}: compiled {g}, direct {w}"
        );
    }
}

#[test]
fn compiled_double_matches_evaluation() {
    run(Some("double"));
}

#[test]
fn compiled_template_matches_evaluation() {
    run(None);
}
