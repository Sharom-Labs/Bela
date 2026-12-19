use std::{fs, path::Path, process::Command};
use bela_core::Context;
use bela_eval::Program;

fn run(cmd: &mut Command) -> String {
    let result = cmd.output().unwrap();
    assert!(
        result.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn emitted_sources_compile_and_match_scalar_interpreter() {
    let c = Context::new();
    let (x, y) = (
        c.symbol("x; malicious-looking but only a symbol"),
        c.symbol("y"),
    );
    let u = &x + &y;
    let p = Program::compile(
        &[x.clone(), y.clone()],
        &[
            u.cos() + u.powi(2),
            u.sin() + y.exp(),
            x.powi(-3) * y.pow(&x),
            u.sinh() + u.cosh() + u.tanh() + u.tan() + u.cos() + u.exp().log(),
            c.rational(1, 7).unwrap(),
            u.powi(-2),
            u.powi(3),
            u.powi(-3),
            u.powi(9),
        ],
    )
    .unwrap();
    let dir = std::env::temp_dir().join(format!("bela-eval-emission-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let verify = |exe: &Path| {
        let printed = run(&mut Command::new(exe));
        let got: Vec<f64> = printed
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let want: Vec<_> = [[0.75, 1.25], [2.125, 0.5]]
            .into_iter()
            .flat_map(|pnt| p.evaluate(&pnt).unwrap())
            .collect();
        assert_eq!(got.len(), want.len());
        for (a, b) in got.into_iter().zip(want) {
            assert!((a - b).abs() <= 2e-12 * b.abs().max(1.));
        }
    };
    let c_file = dir.join("sample.c");
    let c_exe = dir.join("sample-c.exe");
    let c_source = p.emit_c().unwrap();
    let rust_source = p.emit_rust().unwrap();
    assert_eq!(c_source.matches("    bela_sincos(r").count(), 1);
    assert_eq!(rust_source.matches(".sin_cos()").count(), 1);
    assert_eq!(c_source.matches("const double p2_2 = ").count(), 1);
    assert_eq!(rust_source.matches("let p2_2 = ").count(), 1);
    fs::write(&c_file, c_source + "\n#include <stdio.h>\nint main(void) { double in[2][2]={{.75,1.25},{2.125,.5}}, out[9]; for(int i=0;i<2;++i){bela_eval_point(in[i],out); for(int j=0;j<9;++j) printf(\"%.17g\\n\",out[j]);} return 0;}\n").unwrap();
    run(
        Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()))
            .arg("-std=c99")
            .arg(&c_file)
            .arg("-lm")
            .arg("-o")
            .arg(&c_exe),
    );
    verify(&c_exe);
    let rs_file = dir.join("sample.rs");
    let rs_exe = dir.join("sample-rs.exe");
    fs::write(&rs_file, p.emit_rust().unwrap() + "\nfn main() { for input in [[0.75,1.25],[2.125,0.5]] {let mut out=[0.;9];bela_eval_point(&input, &mut out);for x in out {println!(\"{x:.17e}\");}} }\n").unwrap();
    run(
        Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .arg(&rs_file)
            .arg("-o")
            .arg(&rs_exe),
    );
    verify(&rs_exe);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn optimized_primitives_round_trip_through_both_emitters() {
    use bela_eval::stability::{Rewrite, optimize};
    let c = Context::new();
    let x = c.symbol("x");
    let inputs = std::slice::from_ref(&x);
    let sample = 2f64.powi(-54);
    let log = optimize(inputs, &(&x + 1).log(), &[&[sample]]).unwrap();
    let exp = optimize(inputs, &(x.exp() - c.one()), &[&[sample]]).unwrap();
    assert_eq!(log.report.rewrite, Some(Rewrite::Log1p));
    assert_eq!(exp.report.rewrite, Some(Rewrite::Expm1));
    let p = Program::compile(inputs, &[log.expression, exp.expression]).unwrap();
    let dir =
        std::env::temp_dir().join(format!("bela-eval-stable-emission-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let c_file = dir.join("stable.c");
    let c_exe = dir.join("stable-c.exe");
    fs::write(&c_file, p.emit_c().unwrap() + "\n#include <stdio.h>\nint main(void) { double in[] = {0x1p-54}, out[2]; bela_eval_point(in,out); printf(\"%.17g %.17g\\n\",out[0],out[1]); }\n").unwrap();
    run(
        Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()))
            .arg("-std=c99")
            .arg(&c_file)
            .arg("-lm")
            .arg("-o")
            .arg(&c_exe),
    );
    let rs_file = dir.join("stable.rs");
    let rs_exe = dir.join("stable-rs.exe");
    fs::write(&rs_file, p.emit_rust().unwrap() + "\nfn main() { let mut out=[0.;2]; bela_eval_point(&[f64::EPSILON / 4.0], &mut out); println!(\"{:.17e} {:.17e}\", out[0], out[1]); }\n").unwrap();
    run(
        Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .arg(&rs_file)
            .arg("-o")
            .arg(&rs_exe),
    );
    for exe in [c_exe, rs_exe] {
        let text = run(&mut Command::new(exe));
        let actual: Vec<f64> = text
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect();
        let want = p.evaluate(&[sample]).unwrap();
        assert_eq!(actual.len(), want.len());
        for (a, b) in actual.into_iter().zip(want) {
            assert!((a - b).abs() <= 2.0 * f64::EPSILON * b.abs());
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
