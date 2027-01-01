//! The older system solvers of `sympy/solvers/ode/ode.py`
//! (`classify_sysode` and the two- and three-equation types), which
//! `dsolve` falls back to when `dsolve_system` can't solve a system.
#[allow(unused_imports)]
use crate::prelude::*;

use super::dict::{Dict, Val};
use super::{algebraic, extract_funcs};
use crate::expr::{Context, Expr};
use crate::function::FunctionHead;
use crate::ode::deutils::ode_order;
use crate::ode::dsolve::{DsolveOut, OdeOpts, dsolve, solve_ics};
use crate::ode::problem::{constant_exclusions, numbered_symbols};
use crate::ode::util::*;
use crate::solve::{SolveFlags, SolveOutput};
use crate::{Error, Result};

/// A `func` entry of `classify_sysode`: one function, or the functions
/// whose highest derivative is in the same equation.
pub type FuncEntry = Vec<Expr>;

/// `func_coeff`: `{(j, func, k): coefficient}`.
pub type FuncCoeff = Vec<((usize, Expr, usize), Expr)>;

/// The result of `classify_sysode`.
#[derive(Clone, Debug)]
pub struct SysMatch {
    pub no_of_equation: usize,
    pub eq: Vec<Expr>,
    pub func: Vec<FuncEntry>,
    pub order: Vec<(Expr, usize)>,
    pub func_coeff: FuncCoeff,
    pub is_linear: bool,
    pub type_of_equation: Option<String>,
}

fn fc(m: &FuncCoeff, j: usize, f: &Expr, k: usize) -> Result<Expr> {
    m.iter()
        .find(|((a, b, cc), _)| *a == j && b == f && *cc == k)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| Error::Key(format!("({j}, {}, {k})", sstr(f))))
}

fn first_t(c: &Context, eqs: &[Expr]) -> Result<Expr> {
    let _ = c;
    let ds: Vec<Expr> = eqs.iter().flat_map(derivatives).collect();
    let d = ds
        .first()
        .ok_or_else(|| Error::Index("list index out of range".into()))?;
    atoms_where(d, is_symbol)
        .first()
        .cloned()
        .ok_or_else(|| Error::Index("list index out of range".into()))
}

mod classification;
mod linear;
mod nonlinear;
mod solving;

pub use classification::{classify_sysode, classify_sysode_match};
use linear::check_linear_2eq_order1;
use linear::single;
use linear::sysode_linear_2eq_order1;
use nonlinear::check_nonlinear_2eq_order1;
use nonlinear::check_nonlinear_3eq_order1;
use nonlinear::check_type5;
use solving::constants;
pub use solving::dsolve_legacy;
use solving::{dsolve_rhs, with_constant};
