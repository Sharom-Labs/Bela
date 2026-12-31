//! `pdsolve` for the equation given as argument, in SymPy's notation with
//! zero on the right side: `Derivative(u(x, y), x) + Derivative(u(x, y), y)`.
//! Further arguments, in pairs, are initial data: `u(x, 0)` `sin(x)`, and
//! `y:u(x, 0)` for the derivative by `y` there.

use bela_core::function::FunctionHead;
use bela_core::{Context, Expr};

fn main() {
    bela_engine::install_all();
    let c = Context::new();
    let read = |text: &String| -> Expr {
        bela_parsing::sympy::parse_expr(&c, text).unwrap_or_else(|_| panic!("cannot read {text}"))
    };
    let given: Vec<String> = std::env::args().skip(1).collect();
    let (equation, data) = given.split_first().expect("an equation");
    let equation = read(equation);
    let place = |text: &String| -> Expr {
        let Some((by, at)) = text.split_once(':') else {
            return read(text);
        };
        let function = bela_ode::ode::util::derivatives(&equation)[0].args()[0].clone();
        let (by, at) = (read(&by.to_string()), read(&at.to_string()));
        let i = function.args().iter().position(|v| *v == by);
        let value = at.args()[i.expect("a variable")].clone();
        let slope = bela_ode::ode::util::diff(&c, &function, &by).expect("a derivative");
        c.subs_node(&slope, &[by], &[value]).expect("a place")
    };
    let data: Vec<(Expr, Expr)> = data
        .chunks_exact(2)
        .map(|d| (place(&d[0]), read(&d[1])))
        .collect();
    let f = FunctionHead::undefined("F", &[]).expect("a function");
    match bela_pde::pdsolve(&c, &equation, None, "default", &f, &data) {
        Ok(bela_pde::PdeAnswer::Solutions(s)) => {
            for e in s.list() {
                println!("{e}");
            }
        }
        Ok(bela_pde::PdeAnswer::All(_)) => {}
        Err(e) => println!("refused: {e}"),
    }
}
