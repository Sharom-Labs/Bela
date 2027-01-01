//! `pdsolve` on equations written in SymPy's notation.

use bela_core::function::FunctionHead;
use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::diff;
use bela_pde::{PdeAnswer, pdsolve};

pub fn read(c: &Context, text: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, text).unwrap_or_else(|_| panic!("cannot read {text}"))
}

/// `u(x, 0)`, or the derivative by `y` there, written `y: u(x, 0)`.
fn place(c: &Context, text: &str) -> Result<Expr> {
    let Some((by, at)) = text.split_once(": ") else {
        return Ok(read(c, text));
    };
    let (by, u) = (read(c, by), read(c, "u(x, y)"));
    c.subs_node(&diff(c, &u, &by)?, &[by], &[read(c, at).args()[1].clone()])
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
        .map(|(at, value)| Ok((place(&c, at)?, read(&c, value))))
        .collect::<Result<_>>()?;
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
