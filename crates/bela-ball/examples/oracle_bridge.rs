//! Line-oriented test-only bridge. Dyadics cross the boundary as exact integers.
use std::io::{self, BufRead};
use bela_ball::{Ball, Dyadic, Precision, Result};

fn evaluate(fields: &[&str]) -> Result<String> {
    let p = Precision::new(fields[1].parse().expect("precision"))?;
    let dyadic = |i: usize| {
        Dyadic::new(
            fields[i].parse().expect("coefficient"),
            fields[i + 1].parse().expect("exponent"),
        )
    };
    let a = Ball::new(dyadic(2)?, dyadic(4)?)?;
    let b = Ball::new(dyadic(6)?, dyadic(8)?)?;
    let result = match fields[0] {
        "add" => a.add(&b, p),
        "sub" => a.sub(&b, p),
        "mul" => a.mul(&b, p),
        "div" => a.div(&b, p),
        "sqrt" => a.sqrt(p),
        "exp" => a.exp(p),
        "log" => a.log(p),
        "sin" => a.sin(p),
        "cos" => a.cos(p),
        "atan" => a.atan(p),
        "pi" => Ball::pi(p),
        "neg" => Ok(a.neg()),
        "lt" => return Ok(format!("{:?}", a.less_than(&b)?)),
        "le" => return Ok(format!("{:?}", a.less_equal(&b)?)),
        "eq" => return Ok(format!("{:?}", a.equal(&b)?)),
        _ => panic!("test protocol operation"),
    }?;
    let (lo, hi) = result.bounds()?;
    Ok(format!(
        "{} {} {} {}",
        lo.coefficient(),
        lo.exponent(),
        hi.coefficient(),
        hi.exponent()
    ))
}
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read test input");
        let fields: Vec<_> = line.split_whitespace().collect();
        assert_eq!(
            fields.len(),
            10,
            "test protocol requires operation, precision and four dyadics"
        );
        match evaluate(&fields) {
            Ok(result) => println!("{result}"),
            Err(error) => println!("ERR:{error}"),
        }
    }
}
