//! Runtime-independent results of the Diophantine integer helpers.
use crate::diophantine::{Coeffs, DiopEq};
use crate::diophantine::{descent as dd, numbers as nb, pell, power};
use crate::prelude::*;
use num_bigint::BigInt;
use bela_core::{Context, Error, Expr, Result};

#[derive(Debug, PartialEq, Eq)]
pub enum Output {
    None,
    Bool(bool),
    Int(BigInt),
    Expr(Expr),
    Tuple(Vec<Output>),
    List(Vec<Output>),
    Set(Vec<Output>),
}
fn tuple(values: impl IntoIterator<Item = BigInt>) -> Output {
    Output::Tuple(values.into_iter().map(Output::Int).collect())
}

pub fn integer(op: &str, args: &[BigInt]) -> Result<Output> {
    use Output::{Bool, Int, List, None, Set, Tuple};
    Ok(match (op, args) {
        ("square_factor", [x]) => Int(nb::square_factor(x)),
        ("reconstruct", [x, y, z]) => Int(nb::reconstruct(x, y, z)?),
        ("sqf_normal", [x, y, z]) => {
            let (s, f, n) = nb::sqf_normal(x, y, z)?;
            Tuple(vec![tuple(s), tuple(f), tuple(n)])
        }
        ("prime_as_sum_of_two_squares", [p]) => match nb::prime_as_sum_of_two_squares(p)? {
            Some((x, y)) => tuple([x, y]),
            std::option::Option::None => None,
        },
        ("sum_of_three_squares", [n]) => nb::sum_of_three_squares(n)?.map(tuple).unwrap_or(None),
        ("sum_of_four_squares", [n]) => tuple(nb::sum_of_four_squares(n)?),
        ("can_do_sum_of_squares", [n, k]) => match nb::can_do_sum_of_squares(n, k) {
            nb::CanDo::No => Bool(false),
            nb::CanDo::Yes => Bool(true),
            nb::CanDo::Prime => Int(1.into()),
        },
        ("cornacchia", [x, y, m]) => Set(nb::cornacchia(x, y, m)?
            .into_iter()
            .map(|(p, q)| tuple([p, q]))
            .collect()),
        ("ldescent", [x, y]) => match dd::ldescent(x, y)? {
            Some((w, p, q)) => tuple([w, p, q]),
            std::option::Option::None => None,
        },
        ("descent", [x, y]) => {
            let (p, q, r) = dd::descent(x, y)?;
            tuple([p, q, r])
        }
        ("gaussian_reduce", [w, x, y]) => {
            let (p, q) = dd::gaussian_reduce(w, x, y)?;
            tuple([p, q])
        }
        ("holzer", [x, y, z, p, q, r]) => {
            let (u, v, w) = dd::holzer(x, y, z, p, q, r)?;
            tuple([u, v, w])
        }
        ("length", [p, q, d]) => Int(pell::length(p, q, d)?.into()),
        ("equivalent", [u, v, r, s, d, n]) => Bool(pell::equivalent(u, v, r, s, d, n)?),
        ("divisible", [x, y]) => Bool(nb::divisible(x, y)?),
        ("rational_pq", [p, q]) => {
            let (u, v) = nb::rational_pq(p, q)?;
            tuple([u, v])
        }
        ("nint_or_floor", [p, q]) => Int(nb::nint_or_floor(p, q)?),
        ("partition", [n]) => List(
            power::partition(n, std::option::Option::None, false)?
                .into_iter()
                .map(tuple)
                .collect(),
        ),
        ("partition", [n, k, zeros]) => List(
            power::partition(n, Some(k), *zeros != BigInt::from(0))?
                .into_iter()
                .map(tuple)
                .collect(),
        ),
        _ => return Err(Error::InvalidArgument(format!("unknown op {op}"))),
    })
}

pub fn quadratic_equation(c: &Context, variables: &[Expr], coeff: Coeffs) -> Result<DiopEq> {
    let equation = c.add(coeff.0.iter().map(|(key, value)| {
        c.mul([key.clone(), c.integer(value.clone())])
            .expect("same context")
    }))?;
    let equation = c.diop_eq(&equation, Some(variables))?;
    Ok(DiopEq { coeff, ..equation })
}

pub fn pell_solution(c: &Context, solution: pell::DnSol, t: &Expr) -> Result<Output> {
    Ok(match solution {
        pell::DnSol::Pair(a, b) => tuple([a, b]),
        pell::DnSol::ConstT(a) => Output::Tuple(vec![Output::Int(a), Output::Expr(t.clone())]),
        pell::DnSol::LinT(a) => Output::Tuple(vec![
            Output::Expr(c.mul([c.integer(a), t.clone()])?),
            Output::Expr(t.clone()),
        ]),
    })
}

pub fn tuple_solution(
    c: &Context,
    op: &str,
    eq: &Expr,
    parameter: Option<&Expr>,
) -> Result<Option<Vec<Option<Expr>>>> {
    match op {
        "linear" => c.diop_linear(eq, parameter),
        "ternary" => c.diop_ternary_quadratic(eq, false, false),
        "ternary_param" => c.diop_ternary_quadratic(eq, true, false),
        "normal" => c.diop_ternary_quadratic(eq, false, true),
        "normal_param" => c.diop_ternary_quadratic(eq, true, true),
        "pythagorean" => c
            .diop_general_pythagorean(eq, parameter)
            .map(|result| result.map(|row| row.into_iter().map(Some).collect())),
        "parametrize" => c.parametrize_ternary_quadratic(eq),
        _ => Err(Error::InvalidArgument(format!("unknown op {op}"))),
    }
}

pub fn set_solution(
    c: &Context,
    op: &str,
    eq: &Expr,
    parameter: Option<&Expr>,
    limit: crate::diophantine::Limit,
) -> Result<Option<Vec<Vec<Expr>>>> {
    match op {
        "quadratic" => c.diop_quadratic(eq, parameter),
        "univariate" => c
            .diop_univariate(eq)
            .map(|result| result.map(|row| row.into_iter().map(|e| vec![e]).collect())),
        "squares" => c.diop_general_sum(eq, limit, false),
        "even_powers" => c.diop_general_sum(eq, limit, true),
        _ => Err(Error::InvalidArgument(format!("unknown op {op}"))),
    }
}
