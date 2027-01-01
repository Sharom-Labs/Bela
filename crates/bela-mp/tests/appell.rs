//! The Appell function against quadrature of its integral with 20 more digits
//! (`data/appell.txt`), relative to the size of the value.

use std::time::Instant;

use bela_mp::int::Int;
use bela_mp::mpf::{Mpf, Rnd, from_rational, from_str, mpf_sub, to_float};
use bela_mp::special::{Num, appellf1};

fn real(text: &str, prec: i64) -> Mpf {
    let (p, q) = text.split_once('/').expect("a fraction");
    let int = |t: &str| t.parse::<Int>().expect("an integer");
    from_rational(&int(p), &int(q), prec, Rnd::Nearest).expect("nonzero")
}

fn number(text: &str, prec: i64) -> Num {
    match text.split_once(',') {
        Some((re, im)) => Num::C((real(re, prec), real(im, prec))),
        None => Num::R(real(text, prec)),
    }
}

#[test]
fn values_agree_with_quadrature() {
    let path = std::env::var("APPELL_GRID")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/appell.txt").into());
    let data = std::fs::read_to_string(path).expect("the reference values");
    let (mut wrong, mut count) = (Vec::new(), 0);
    for line in data.lines().filter(|line| !line.starts_with('#')) {
        let words: Vec<&str> = line.split(' ').collect();
        let digits: i32 = words[1].parse().expect("digits");
        let prec = (f64::from(digits) * std::f64::consts::LOG2_10) as i64 + 4;
        let v: Vec<Num> = words[2..8].iter().map(|w| number(w, prec + 80)).collect();
        let start = Instant::now();
        let found = bela_par::work::limited(1 << 40, || {
            appellf1(&v[0], &v[1], &v[2], &v[3], &v[4], &v[5], prec)
        });
        let time = start.elapsed();
        let (value, used) = found.expect("within the limit");
        count += 1;
        let (re, im) = match value {
            Ok(Num::R(re)) => (re, Mpf::zero()),
            Ok(Num::C(z)) => z,
            Err(error) => {
                wrong.push(format!("{error:?}: {line}"));
                continue;
            }
        };
        let wide = prec + 80;
        let expected = |w: &str| from_str(w, wide, Rnd::Nearest).expect("a number");
        let (r, i) = (expected(words[8]), expected(words[9]));
        let f = |x: &Mpf| to_float(x, Rnd::Nearest);
        let off = f(&mpf_sub(&re, &r, wide, Rnd::Nearest)).hypot(f(&mpf_sub(
            &im,
            &i,
            wide,
            Rnd::Nearest,
        )));
        let error = off / f(&r).hypot(f(&i));
        if std::env::var_os("APPELL_GRID").is_some() {
            println!("{time:?} {} {error:.1e} {line}", used);
        }
        if error.is_nan() || error > 0.5 * 10f64.powi(-digits) {
            wrong.push(format!("error {error:.1e}: {line}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {count}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(count > 0);
}
