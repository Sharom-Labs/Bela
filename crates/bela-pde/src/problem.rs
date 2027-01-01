//! An equation as an expression in the variables, the unknown function, and
//! its derivatives, each written as a symbol.

use bela_core::hash::ExprMap;
use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;

/// `equation = 0` for `function`, with a symbol for each derivative.
#[derive(Clone, Debug)]
pub struct Problem {
    pub equation: Expr,
    pub function: Expr,
    pub variables: Vec<Expr>,
    /// The symbol that stands for the function in `form`.
    pub value: Expr,
    /// The derivatives in the equation: the variables (repeated) and the
    /// symbol of each.
    pub derivatives: Vec<(Vec<Expr>, Expr)>,
    /// The equation in these symbols.
    pub form: Expr,
}

impl Problem {
    /// `None` when the function has one variable, or occurs in another way
    /// than by itself and under plain derivatives.
    pub fn new(c: &Context, equation: &Expr, function: &Expr) -> Result<Option<Problem>> {
        let equation = if is_eq(equation) {
            sub(c, &lhs(equation), &rhs(equation))
        } else {
            equation.clone()
        };
        let variables = function.args().to_vec();
        if variables.len() < 2 || variables.iter().any(|v| !is_symbol(v)) {
            return Ok(None);
        }
        let value = dummy(c, "u");
        let mut names = ExprMap::default();
        names.insert(function.clone(), value.clone());
        let mut found = vec![];
        for d in bela_ode::ode::util::derivatives(&equation) {
            if d.args()[0] != *function {
                continue;
            }
            let numeric = variable_count(&d)
                .iter()
                .all(|(v, n)| variables.contains(v) && is_integer_lit(n));
            if !numeric {
                return Ok(None);
            }
            let name = dummy(c, "p");
            names.insert(d.clone(), name.clone());
            found.push((bela_ode::ode::util::variables(&d), name));
        }
        let form = c.xreplace_one(&equation, &names);
        let head = head(function);
        if applied_undefs(&form)
            .iter()
            .any(|f| bela_ode::ode::util::head(f).map(|h| h.id()) == head.as_ref().map(|h| h.id()))
        {
            return Ok(None);
        }
        Ok(Some(Problem {
            equation,
            function: function.clone(),
            variables,
            value,
            derivatives: found,
            form,
        }))
    }

    pub fn order(&self) -> usize {
        self.derivatives
            .iter()
            .map(|(v, _)| v.len())
            .max()
            .unwrap_or(0)
    }

    /// The symbol of the first derivative by each variable, `None` for one
    /// that does not occur.
    pub fn slopes(&self) -> Vec<Option<Expr>> {
        self.variables
            .iter()
            .map(|v| {
                self.derivatives
                    .iter()
                    .find(|(by, _)| by.len() == 1 && by[0] == *v)
                    .map(|(_, name)| name.clone())
            })
            .collect()
    }
}
