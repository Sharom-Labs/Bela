//! Linear equations: `Linear.solve`, `diop_linear` and
//! `base_solution_linear`, which splits `a_0*x_0 + ... + a_n*x_n = c` into
//! bivariate equations solved one after the other.
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;
use num_traits::Zero as _;

use super::classify::{DiopEq, DiopType, as_z, coeff_z};
use super::descent::{LinearParts, base_solution_linear_parts};
use super::numbers::{Z, igcd};
use super::solutions::SolutionSet;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};

/// `'%s' % sym`: a symbol's name (its `str`).
pub(crate) fn symbol_name(e: &Expr) -> String {
    match e.node() {
        Node::Symbol(s) => s.name().to_string(),
        _ => format!("{e:?}"),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineLinearContext {
    /// `base_solution_linear(c, a, b, t)`: `None` for no solution.
    fn base_solution_linear(
        &self,
        c: &Z,
        a: &Z,
        b: &Z,
        t: Option<&Expr>,
    ) -> Result<Option<(Expr, Expr)>>;
    /// `diop_linear(eq, param)`: `None` when `eq` is not linear.
    fn diop_linear(&self, eq: &Expr, param: Option<&Expr>) -> Result<Option<Vec<Option<Expr>>>>;
}

impl DiophantineLinearContext for crate::Context {
    fn base_solution_linear(
        &self,
        c: &Z,
        a: &Z,
        b: &Z,
        t: Option<&Expr>,
    ) -> Result<Option<(Expr, Expr)>> {
        let Some(LinearParts { x0, xt, y0, yt }) = base_solution_linear_parts(c, a, b)? else {
            return Ok(None);
        };
        let lin = |k: &Z, kt: &Z| match t {
            None => self.integer(k.clone()),
            Some(t) => self.add_(vec![
                self.integer(k.clone()),
                self.mul_(vec![self.integer(kt.clone()), t.clone()]),
            ]),
        };
        if c.is_zero() && t.is_none() {
            return Ok(Some((self.zero(), self.zero())));
        }
        Ok(Some((lin(&x0, &xt), lin(&y0, &yt))))
    }
    fn diop_linear(&self, eq: &Expr, param: Option<&Expr>) -> Result<Option<Vec<Option<Expr>>>> {
        let (t, d) = self.classify_diop(eq)?;
        if t != DiopType::Linear {
            return Ok(None);
        }
        let parameters = match param {
            Some(p) => Some(self.int_symbols(&format!("{}_", symbol_name(p)), 0, d.dimension)?),
            None => None,
        };
        let params = self.diop_pre_solve(&d, t, parameters.as_deref())?;
        let mut result = self.diop_solve_linear(&d, &params)?;
        if param.is_none() {
            let rep: Vec<(Expr, Expr)> = result
                .parameters
                .iter()
                .map(|p| (p.clone(), self.zero()))
                .collect();
            result = result.subs(self, &rep)?;
        }
        Ok(Some(match result.sols.first() {
            Some(s) => s.iter().cloned().map(Some).collect(),
            None => vec![None; result.parameters.len()],
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiophantineLinearContextInternal {
    /// `Linear(eq).solve(parameters)`.
    fn diop_solve_linear(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet>;
}

impl DiophantineLinearContextInternal for crate::Context {
    fn diop_solve_linear(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet> {
        let coeff = &d.coeff;
        let var = &d.free_symbols;
        let mut result = SolutionSet::new(var, params);
        let mut c: Expr = self.integer(-coeff.get(&self.one()));
        if var.len() == 1 {
            let cz = as_z(&c).expect("an integer");
            let a = coeff.get(&var[0]);
            if a.is_zero() {
                return Err(Error::ZeroDivision(
                    "integer division or modulo by zero".into(),
                ));
            }
            let (q, r) = cz.div_mod_floor(&a);
            if r.is_zero() {
                result.add(self, vec![self.integer(q)])?;
            }
            return Ok(result);
        }
        let mut a: Vec<Z> = var.iter().map(|v| coeff.get(v)).collect();
        let mut b: Vec<Z> = vec![];
        let n = a.len();
        if n > 2 {
            b.push(igcd(&[a[n - 2].clone(), a[n - 1].clone()]));
            a[n - 2] = a[n - 2].div_floor(&b[0]);
            a[n - 1] = a[n - 1].div_floor(&b[0]);
            for i in (1..=n - 3).rev() {
                let g = igcd(&[b[0].clone(), a[i].clone()]);
                b[0] = b[0].div_floor(&g);
                a[i] = a[i].div_floor(&g);
                b.insert(0, g);
            }
        }
        b.push(a[n - 1].clone());
        let mut solutions = vec![];
        for (ai, bi) in a.iter().zip(&b) {
            let (mut tot_x, mut tot_y) = (vec![], vec![]);
            for arg in self.make_add_args(&c) {
                let (k, p, pnew) = if let Some(k) = as_z(&arg) {
                    (k, self.one(), params[0].clone())
                } else {
                    let (k, p) = self.as_coeff_mul(&arg);
                    let k = coeff_z(&k).expect("an integer coefficient");
                    let i = params.iter().position(|q| *q == p).ok_or_else(|| {
                        Error::InvalidArgument("tuple.index(x): x not in tuple".into())
                    })?;
                    let pnew = params
                        .get(i + 1)
                        .cloned()
                        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
                    (k, p, pnew)
                };
                let sol = self.base_solution_linear(&k, ai, bi, Some(&pnew))?;
                let (mut sx, mut sy) = match sol {
                    Some(s) => s,
                    None if p.is_one() => return Ok(result),
                    None => {
                        return Err(Error::Type(
                            "unsupported operand type(s) for +: 'NoneType'".into(),
                        ));
                    }
                };
                if !p.is_one() {
                    // convert a + b*pnew -> a*p + b*pnew
                    let conv = |s: &Expr| match s.node() {
                        Node::Add(xs) => self.add_(vec![
                            self.mul_(vec![xs[0].clone(), p.clone()]),
                            xs[1].clone(),
                        ]),
                        _ => s.clone(),
                    };
                    sx = conv(&sx);
                    sy = conv(&sy);
                }
                tot_x.push(sx);
                tot_y.push(sy);
            }
            solutions.push(self.add_(tot_x));
            c = self.add_(tot_y);
        }
        solutions.push(c);
        result.add(self, solutions)?;
        Ok(result)
    }
}
