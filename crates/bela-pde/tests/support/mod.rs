//! `pdsolve` on equations written in SymPy's notation.

use bela_core::function::FunctionHead;
use bela_core::{Context, Expr, Result};
use bela_pde::{PdeAnswer, pdsolve};

pub fn read(c: &Context, text: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, text).unwrap_or_else(|_| panic!("cannot read {text}"))
}

/// The answer as text, or the error. `p`, `q`, and `U` are `u_x`, `u_y`,
/// and `u`, as functions of `x` and `y`.
pub fn solve(equation: &str, data: &[(&str, &str)]) -> Result<String> {
    bela_engine::install_all();
    let c = Context::new();
    let names: Vec<(Expr, Expr)> = [
        ("p", "Derivative(u(x, y), x)"),
        ("q", "Derivative(u(x, y), y)"),
        ("U", "u(x, y)"),
    ]
    .iter()
    .map(|(name, e)| (read(&c, name), read(&c, e)))
    .collect();
    let equation = c.subs_dict(&read(&c, equation), &names)?;
    let data: Vec<(Expr, Expr)> = data
        .iter()
        .map(|(at, value)| (read(&c, at), read(&c, value)))
        .collect();
    let f = FunctionHead::undefined("F", &[])?;
    match pdsolve(&c, &equation, None, "default", &f, &data)? {
        PdeAnswer::Solutions(s) => Ok(s
            .list()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")),
        PdeAnswer::All(_) => panic!("a dictionary"),
    }
}
