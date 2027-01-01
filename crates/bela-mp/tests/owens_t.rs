//! Owen's T function against quadrature of its integral with 25 more digits
//! (`data/owens_t.txt`), in each part of the value.

use bela_mp::mpf::{Mpf, Rnd, from_str, mpf_sub, to_float};
use bela_mp::special::{Num, owens_t};

const R: Rnd = Rnd::Nearest;

fn number(re: &str, im: &str, prec: i64) -> Num {
    let real = |text: &str| from_str(text, prec, R).expect("a number");
    match im {
        "-" => Num::R(real(re)),
        _ => Num::C((real(re), real(im))),
    }
}

/// The value for the arguments `re im re im`, with `-` for no imaginary part.
fn value(arguments: &str, prec: i64) -> (Mpf, Mpf) {
    let w: Vec<&str> = arguments.split(' ').collect();
    let (h, a) = (
        number(w[0], w[1], prec + 200),
        number(w[2], w[3], prec + 200),
    );
    match owens_t(&h, &a, prec).expect(arguments) {
        Num::R(re) => (re, Mpf::zero()),
        Num::C(z) => z,
    }
}

fn distance(x: &Mpf, y: &Mpf) -> f64 {
    to_float(&mpf_sub(x, y, 2000, R), R).abs()
}

/// Real and complex arguments of every size, on the cuts, close to them, and
/// close to their ends `I` and `-I`. `h` and `a` are decimal numbers.
#[test]
fn values_agree_with_quadrature() {
    let mut wrong = vec![];
    for line in include_str!("data/owens_t.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let (arguments, rest) = line.split_once(" : ").expect("arguments");
        let (bits, expected) = rest.split_once(" : ").expect("bits");
        let prec: i64 = bits.parse().expect("bits");
        let (re, im) = expected.split_once(' ').expect("two parts");
        let part = |text: &str| from_str(text, prec + 100, R).expect("a number");
        let (r, i) = (part(re), part(im));
        let (x, y) = value(arguments, prec);
        let accurate = |found: &Mpf, wanted: &Mpf| {
            let size = to_float(wanted, R).abs();
            distance(found, wanted) <= size * 2f64.powi(2 - prec as i32)
        };
        if !(accurate(&x, &r) && accurate(&y, &i)) {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// On a cut the value is that of `atan(a)`: from the right of `I*b`, and from the
/// left of `-I*b`.
#[test]
fn a_cut_belongs_to_the_side_of_the_arctangent() {
    for h in ["0", "0.5", "9", "40"] {
        let at = |a: &str| value(&format!("{h} - {a}"), 53);
        let (on, right) = (at("0 2.5"), at("1e-25 2.5"));
        // For a larger h the value itself is large, and so is its slope.
        if matches!(h, "0" | "0.5") {
            assert!(distance(&on.0, &right.0) < 1e-20, "{h}: {on:?} {right:?}");
        }
        assert_eq!(to_float(&on.0, R), 0.25);
        assert_eq!(to_float(&at("0 -2.5").0, R), -0.25);
        assert_eq!(to_float(&at("0 0.5").0, R), 0.0);
    }
}
