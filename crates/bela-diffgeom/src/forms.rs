//! Differentials (exterior derivatives) of form fields, and commutators of
//! vector fields.

use super::util::{filled, truthy};
use super::{Dg, Role, Slot, value_error};
use crate::error::Result;
use crate::expr::{Expr, Node};

impl Dg<'_> {
    /// `Differential(form_field)`: 0 for a differential (`d(d(w))` is 0).
    pub fn differential(&self, form: &Expr) -> Result<Expr> {
        if self.contravariant_order(form, false)? != 0 {
            return Err(value_error(
                "A vector field was supplied as an argument to Differential.",
            ));
        }
        if self.is(form, Role::Differential) {
            return Ok(self.c.zero());
        }
        self.node(Role::Differential, std::slice::from_ref(form))
    }

    /// `d(*vector_fields)`: for a 1-form `df(v) = v(f)` (and `df(None)` is
    /// `df`); higher forms by the invariant formula of the exterior
    /// derivative, with commutators.
    pub(crate) fn call_differential(&self, d: &Expr, vs: &[Slot]) -> Result<Expr> {
        for v in vs.iter().flatten() {
            if self.contravariant_order(v, false)? != 1 || self.covariant_order(v, false)? != 0 {
                return Err(value_error(
                    "The arguments supplied to Differential should be vector fields or Nones.",
                ));
            }
        }
        let f = &d.args()[0];
        let k = vs.len();
        if k == 1 {
            if truthy(vs[0].as_ref()) {
                return self.rcall(filled(&vs[0])?, &[Some(f.clone())]);
            }
            return Ok(d.clone());
        }
        // https://en.wikipedia.org/wiki/Exterior_derivative#Invariant_formula
        // df(v1, ... vn) = +/- vi(f(v1..no i..vn))
        //                  +/- f([vi,vj],v1..no i, no j..vn)
        let mut ret = self.c.zero();
        for i in 0..k {
            let rest: Vec<Slot> = without(vs, &[i]);
            let t = self.rcall(filled(&vs[i])?, &[Some(self.rcall(f, &rest)?)])?;
            ret = self.add2(&ret, &self.times(sign(i), &t)?)?;
            for j in i + 1..k {
                let c = self.commutator(filled(&vs[i])?, filled(&vs[j])?)?;
                // A zero commutator has no rcall.
                if truthy(Some(&c)) {
                    let mut args = vec![Some(c)];
                    args.extend(without(vs, &[i, j]));
                    let t = self.rcall(f, &args)?;
                    ret = self.add2(&ret, &self.times(sign(i + j), &t)?)?;
                }
            }
        }
        Ok(ret)
    }

    /// `Commutator(v1, v2)`: computed in the basis when both fields are in
    /// one coordinate system, else unevaluated.
    pub fn commutator(&self, v1: &Expr, v2: &Expr) -> Result<Expr> {
        for v in [v1, v2] {
            if self.covariant_order(v, false)? != 0 || self.contravariant_order(v, false)? != 1 {
                return Err(value_error(
                    "Only commutators of vector fields are supported.",
                ));
            }
        }
        if v1 == v2 {
            return Ok(self.c.zero());
        }
        let mut systems = self.find_coords(v1);
        for cs in self.find_coords(v2) {
            if !systems.contains(&cs) {
                systems.push(cs);
            }
        }
        if systems.len() != 1 {
            return self.node(Role::Commutator, &[v1.clone(), v2.clone()]);
        }
        if self.is(v1, Role::BaseVectorField) && self.is(v2, Role::BaseVectorField) {
            return Ok(self.c.zero());
        }
        let (bases_1, bases_2) = (
            self.atoms(v1, Role::BaseVectorField),
            self.atoms(v2, Role::BaseVectorField),
        );
        let (e1, e2) = (self.c.expand(v1)?, self.c.expand(v2)?);
        let coeffs_1 = bases_1
            .iter()
            .map(|b| self.vector_coeff(&e1, b))
            .collect::<Result<Vec<_>>>()?;
        let coeffs_2 = bases_2
            .iter()
            .map(|b| self.vector_coeff(&e2, b))
            .collect::<Result<Vec<_>>>()?;
        let mut res = self.c.zero();
        for (c1, b1) in coeffs_1.iter().zip(&bases_1) {
            for (c2, b2) in coeffs_2.iter().zip(&bases_2) {
                let t1 = self.mul2(&self.mul2(c1, &self.call_vector_field(b1, Some(c2))?)?, b2)?;
                let t2 = self.mul2(&self.mul2(c2, &self.call_vector_field(b2, Some(c1))?)?, b1)?;
                res = self.add2(&res, &self.c.sub(&t1, &t2)?)?;
            }
        }
        Ok(res)
    }

    /// `c(f)` for an unevaluated commutator: `v1(v2(f)) - v2(v1(f))`.
    pub(crate) fn call_commutator(&self, c: &Expr, args: &[Slot]) -> Result<Expr> {
        let (v1, v2) = (&c.args()[0], &c.args()[1]);
        let a = self.call(v1, &[Some(self.call(v2, args)?)])?;
        let b = self.call(v2, &[Some(self.call(v1, args)?)])?;
        self.c.sub(&a, &b)
    }

    /// `expr.coeff(b)` for a base vector `b` in an expanded vector field:
    /// the sum of the scalar factors of the terms in `b`.
    fn vector_coeff(&self, expr: &Expr, b: &Expr) -> Result<Expr> {
        let terms: Vec<Expr> = match expr.node() {
            Node::Add(a) => a.to_vec(),
            _ => vec![expr.clone()],
        };
        let mut co = vec![];
        for t in terms {
            if t == *b {
                co.push(self.c.one());
                continue;
            }
            if let Node::Mul(f) = t.node() {
                if let Some(i) = f.iter().position(|x| x == b) {
                    let rest: Vec<Expr> = f
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(_, x)| x.clone())
                        .collect();
                    co.push(self.c.mul(rest)?);
                }
            }
        }
        self.c.add(co)
    }
}

/// `(-1)**i`.
fn sign(i: usize) -> i64 {
    if i % 2 == 0 { 1 } else { -1 }
}

/// The slots without those at `skip`.
fn without(vs: &[Slot], skip: &[usize]) -> Vec<Slot> {
    vs.iter()
        .enumerate()
        .filter(|(i, _)| !skip.contains(i))
        .map(|(_, v)| v.clone())
        .collect()
}
