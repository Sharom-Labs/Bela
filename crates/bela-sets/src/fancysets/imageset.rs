//! `ImageSet(lamda, *base_sets)` and `imageset(f, *sets)`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::is_imageset;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::lambda::is_lambda;
use crate::lazy_or;
use crate::set_node::is_set;
use crate::set_node::set_kind;

fn is_kind(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(c, _) if *c == k)
}

/// `ImageSet._check_sig(sig_i, set_i)`.
fn check_sig(sig: &Expr, set: &Expr) -> bool {
    if matches!(sig.node(), Node::Symbol(_)) {
        return true;
    }
    if is_kind(set, Compound::ProductSet) {
        let sets = set.args();
        if sig.args().len() != sets.len() {
            return false;
        }
        return sig.args().iter().zip(sets).all(|(g, s)| check_sig(g, s));
    }
    true
}

fn flatten_product(sets: &[Expr], out: &mut Vec<Expr>) {
    for s in sets {
        if is_kind(s, Compound::ProductSet) {
            flatten_product(s.args(), out);
        } else {
            out.push(s.clone());
        }
    }
}

/// `itertools.product(*lists)`.
pub(crate) fn cartesian(lists: &[Vec<Expr>]) -> Vec<Vec<Expr>> {
    let mut out: Vec<Vec<Expr>> = vec![vec![]];
    for l in lists {
        let mut next = vec![];
        for prefix in &out {
            for x in l {
                let mut p = prefix.clone();
                p.push(x.clone());
                next.push(p);
            }
        }
        out = next;
    }
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsImagesetContext {
    /// `ImageSet(flambda, *sets)`.
    fn imageset_new(&self, flambda: &Expr, sets: Vec<Expr>) -> Result<Expr>;
    /// `ImageSet.base_set`: the one base set, or the flattened product of
    /// several.
    fn imageset_base_set(&self, s: &Expr) -> Result<Expr>;
    /// `ImageSet.doit()`.
    fn sets_imageset_doit(&self, s: &Expr) -> Result<Expr>;
    /// `imageset(f, *sets)` for a `Lambda` `f`.
    fn imageset(&self, f: &Expr, sets: Vec<Expr>) -> Result<Expr>;
    /// `not s` for a set: only an empty one is falsy.
    fn set_is_falsy(&self, s: &Expr) -> bool;
}

impl FancysetsImagesetContext for crate::Context {
    fn imageset_new(&self, flambda: &Expr, sets: Vec<Expr>) -> Result<Expr> {
        crate::install();
        self.check(flambda)?;
        self.check_all(&sets)?;
        if !is_lambda(flambda) {
            return Err(Error::InvalidArgument(
                "First argument must be a Lambda".into(),
            ));
        }
        let (sig, expr) = self.lambda_parts(flambda)?;
        if sig.args().len() != sets.len() {
            return Err(Error::InvalidArgument("Incompatible signature".into()));
        }
        if !sets.iter().all(is_set) {
            return Err(Error::Type(
                "Set arguments to ImageSet should of type Set".into(),
            ));
        }
        if !sig.args().iter().zip(&sets).all(|(g, s)| check_sig(g, s)) {
            return Err(Error::InvalidArgument(format!(
                "Signature {} does not match sets {}",
                crate::display::to_str(&sig),
                crate::display::to_str(&self.tuple_(sets.clone()))
            )));
        }
        if is_kind(flambda, Compound::IdentityFunction) && sets.len() == 1 {
            return Ok(sets[0].clone());
        }
        let vars = self.lambda_variables(flambda)?;
        let free = self.free_symbols(&expr);
        if !vars.iter().any(|v| free.contains(v)) {
            let is_empty = lazy_or(&sets, |s| self.set_is_empty(s))?;
            match is_empty {
                Some(true) => return Ok(self.empty_set()),
                Some(false) => return self.finite_set(vec![expr], true),
                None => {}
            }
        }
        let mut args = vec![flambda.clone()];
        args.extend(sets);
        Ok(self.set_raw(Compound::ImageSet, args))
    }
    fn imageset_base_set(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        let sets = &s.args()[1..];
        if sets.len() == 1 {
            return Ok(sets[0].clone());
        }
        let mut flat = vec![];
        flatten_product(sets, &mut flat);
        self.product_set(flat)
    }
    fn sets_imageset_doit(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        let f = &s.args()[0];
        let sets = &s.args()[1..];
        let (sig, expr) = self.lambda_parts(f)?;
        if sig.args().len() == 1
            && matches!(sig.args()[0].node(), Node::Symbol(_))
            && crate::build::logic::is_expr(&expr)
        {
            // SetExpr(base_set)._eval_func(f).set
            return match self.set_function(f, &sets[0]) {
                Ok(Some(r)) => Ok(r),
                Ok(None) => self.imageset_new(f, sets.to_vec()),
                Err(e) => Err(e),
            };
        }
        if sets.iter().all(crate::set_node::is_finiteset_flag) {
            let mut out = vec![];
            let lists: Vec<Vec<Expr>> = sets.iter().map(|x| self.elements(x).to_vec()).collect();
            for combo in cartesian(&lists) {
                out.push(self.lambda_call(f, &combo)?);
            }
            return self.finite_set(out, true);
        }
        Ok(s.clone())
    }
    fn imageset(&self, f: &Expr, sets: Vec<Expr>) -> Result<Expr> {
        crate::install();
        self.check(f)?;
        self.check_all(&sets)?;
        if !is_lambda(f) {
            return Err(Error::Type(format!(
                "expecting lambda, Lambda, or FunctionClass, not '{}'.",
                crate::order::class_name(f)
            )));
        }
        if !sets.iter().all(is_set) {
            let names: Vec<String> = sets
                .iter()
                .map(|s| format!("'{}'", crate::order::class_name(s)))
                .collect();
            return Err(Error::InvalidArgument(format!(
                "arguments after mapping should be sets, not [{}]",
                names.join(", ")
            )));
        }
        if sets.len() == 1 {
            let mut f = f.clone();
            let mut set = sets[0].clone();
            let r = match self.set_function(&f, &set) {
                Ok(Some(r)) => {
                    if self.set_is_falsy(&r) {
                        return Ok(r);
                    }
                    r
                }
                Ok(None)
                | Err(Error::Type(_) | Error::BadArguments(_) | Error::RelationalTruth(_)) => {
                    self.imageset_new(&f, vec![set.clone()])?
                }
                Err(e) => return Err(e),
            };
            if is_imageset(&r) {
                f = r.args()[0].clone();
                set = r.args()[1].clone();
            }
            let (_, fexpr) = self.lambda_parts(&f)?;
            let fvars = self.lambda_variables(&f)?;
            if fvars[0] == fexpr {
                return Ok(set);
            }
            if is_imageset(&set) {
                let inner = &set.args()[0];
                let ivars = self.lambda_variables(inner)?;
                if ivars.len() == 1 && fvars.len() == 1 {
                    let (_, iexpr) = self.lambda_parts(inner)?;
                    let body = self.subs(&fexpr, &fvars[0], &iexpr)?;
                    let lam = self.lambda1(&ivars[0], &body)?;
                    return self.imageset(&lam, set.args()[1..].to_vec());
                }
            }
            return Ok(r);
        }
        self.imageset_new(f, sets)
    }
    fn set_is_falsy(&self, s: &Expr) -> bool {
        crate::install();
        match set_kind(s) {
            Some(Compound::EmptySet) => true,
            Some(Compound::FiniteSet) => s.args().is_empty(),
            Some(Compound::Range) => s.args()[0] == s.args()[1],
            _ => false,
        }
    }
}
