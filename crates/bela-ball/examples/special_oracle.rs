//! Line protocol for the independent oracle runner in just/verification.
use std::io::{self, BufRead};
use bela_ball::{Ball, ComplexBall as C, Dyadic, Precision, Result};

fn evaluate(name: &str, z: &C, p: Precision) -> Result<C> {
    let q = |n: i64, d: i64| C::real(Ball::rational(n.into(), d.into(), p)?);
    match name {
        "exp" => z.exp(p),
        "log" => z.log(p),
        "sqrt" => z.sqrt(p),
        "sin" => z.sin(p),
        "cos" => z.cos(p),
        "asin" => z.asin(p),
        "acos" => z.acos(p),
        "atan" => z.atan(p),
        "asinh" => z.asinh(p),
        "acosh" => z.acosh(p),
        "atanh" => z.atanh(p),
        "acot" => z.acot(p),
        "acoth" => z.acoth(p),
        "asec" => z.asec(p),
        "acsc" => z.acsc(p),
        "chi" => z.chi(p),
        "shi" => z.shi(p),
        "fresnelc" => z.fresnel_c(p),
        "fresnels" => z.fresnel_s(p),
        "lowergamma" => z.gamma_lower(&q(3, 4)?, p),
        "uppergamma" => z.gamma_upper(&q(3, 4)?, p),
        "beta" => z.beta(&q(3, 4)?, p),
        "gamma" => z.gamma(p),
        "loggamma" => z.log_gamma(p),
        "zeta" => z.zeta(p),
        "erf" => z.erf(p),
        "erfc" => z.erfc(p),
        "erfi" => z.erfi(p),
        "si" => z.si(p),
        "ci" => z.ci(p),
        "ei" => z.ei(p),
        "li" => z.li(p),
        "ellipk" => z.elliptic_k(p),
        "ellipe" => z.elliptic_e(p),
        "polylog" => z.polylog(&q(2, 1)?, p),
        "besselj" => z.bessel_j(&q(1, 2)?, p),
        "besseli" => z.bessel_i(&q(1, 2)?, p),
        "bessely" => z.bessel_y(&q(1, 2)?, p),
        "besselk" => z.bessel_k(&q(1, 2)?, p),
        "besselj2" => z.bessel_j(&q(2, 1)?, p),
        "besseli2" => z.bessel_i(&q(2, 1)?, p),
        "bessely2" => z.bessel_y(&q(2, 1)?, p),
        "besselk2" => z.bessel_k(&q(2, 1)?, p),
        "hyp1f1" => z.hypergeometric(&[q(3, 4)?], &[q(5, 4)?], p),
        "hyp2f1" => z.hypergeometric(&[q(3, 4)?, q(1, 4)?], &[q(5, 4)?], p),
        "euler" => C::real(Ball::euler_gamma(p)?),
        _ => panic!("unsupported test function: {name}"),
    }
}
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut args = line.split_whitespace();
        let name = args.next().unwrap();
        let p = Precision::new(args.next().unwrap().parse().unwrap()).unwrap();
        let mut dyadic = || {
            Dyadic::new(
                args.next().unwrap().parse().unwrap(),
                args.next().unwrap().parse().unwrap(),
            )
            .unwrap()
        };
        let re = Ball::new(dyadic(), dyadic()).unwrap();
        let im = Ball::new(dyadic(), dyadic()).unwrap();
        match evaluate(name, &C { re, im }, p) {
            Ok(value) => {
                let (a, b) = value.re.bounds().unwrap();
                let (c, d) = value.im.bounds().unwrap();
                for x in [a, b, c, d] {
                    print!("{} {} ", x.coefficient(), x.exponent());
                }
                println!();
            }
            Err(e) => println!("ERR {e}"),
        }
    }
}
