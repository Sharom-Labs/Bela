use super::super::cache::{Val, memo};
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLeadingMeromorphicContextInternal {
    fn eval_is_meromorphic(&self, e: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>>;
    fn pow_is_meromorphic(&self, b: &Expr, ex: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>>;
    fn function_is_meromorphic(
        &self,
        e: &Expr,
        f: Option<Func>,
        args: &[Expr],
        x: &Expr,
        a: &Expr,
    ) -> Result<Option<bool>>;
    /// `Piecewise._eval_is_meromorphic`: select an interior piece through
    /// the original condition's real set, including as_set's validation.
    fn piecewise_is_meromorphic(&self, args: &[Expr], x: &Expr, a: &Expr) -> Result<Option<bool>>;
    /// `a in c.as_set().boundary`. A relation with a symbolic endpoint
    /// can be multivariate; a union can have interior component endpoints.
    /// Neither case is described by a list of the relations' endpoints.
    fn condition_boundary_contains(&self, c: &Expr, a: &Expr) -> Result<bool>;
    /// `type(f).is_singular(a)`: from the class's `_singularities`.
    fn is_singular(&self, f: Func, a: &Expr) -> Result<Option<bool>>;
}

impl AsymptoticLeadingMeromorphicContextInternal for crate::Context {
    fn eval_is_meromorphic(&self, e: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>> {
        if crate::indexed::kind(e).is_some() {
            return Ok(crate::indexed::integration::is_meromorphic(e, x));
        }
        match e.node() {
            Node::Compound(Compound::Tuple | Compound::TupleArg, _) => {
                // Parameter tuples are Basic containers, not Exprs. In
                // particular Function's first-argument dispatch cannot
                // treat them as constant meromorphic scalar expressions.
                Err(crate::Error::Attribute(format!(
                    "'{}' object has no attribute '_eval_is_meromorphic'",
                    crate::order::class_name(e)
                )))
            }
            // AtomicExpr._eval_is_meromorphic
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => {
                Ok(Some(!is_number_class(e) || finite(e) == Some(true)))
            }
            Node::Add(_) | Node::Mul(_) => {
                // _fuzzy_group consumes a generator with quick_exit=True.
                // Do not inspect later terms after None or a second False:
                // their handlers can raise even though the group is settled.
                let mut saw_false = false;
                for t in sympy_args(e) {
                    match self.eval_is_meromorphic(&t, x, a)? {
                        Some(true) => {}
                        Some(false) if !saw_false => saw_false = true,
                        _ => return Ok(None),
                    }
                }
                Ok(Some(!saw_false))
            }
            Node::Pow(_) | Node::Func(..) | Node::Apply(..) => {
                // Asked for the same arguments at each level of a function
                // inside a function.
                let key = [Some(e.clone()), Some(x.clone()), Some(a.clone())];
                let value = memo((31, key.into()), || {
                    Ok(Val::Bool(match e.node() {
                        Node::Pow([b, ex]) => self.pow_is_meromorphic(b, ex, x, a),
                        Node::Func(f, args) => {
                            self.function_is_meromorphic(e, Some(*f), args, x, a)
                        }
                        _ => self.function_is_meromorphic(e, None, e.args(), x, a),
                    }?))
                })?;
                match value {
                    Val::Bool(known) => Ok(known),
                    _ => unreachable!("a truth value"),
                }
            }
            _ => {
                if e == x || !self.has_free(e, x) {
                    Ok(Some(true))
                } else {
                    Ok(None)
                }
            }
        }
    }
    fn pow_is_meromorphic(&self, b: &Expr, ex: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>> {
        let base_merom = self.eval_is_meromorphic(b, x, a)?;
        if is_integer_lit(ex) {
            return Ok(base_merom);
        }
        let exp_merom = self.eval_is_meromorphic(ex, x, a)?;
        match base_merom {
            Some(false) => {
                return Ok(if exp_merom == Some(true) {
                    Some(false)
                } else {
                    None
                });
            }
            None => return Ok(None),
            Some(true) => {}
        }
        let bv = self.subs1(b, x, a)?;
        let b_zero = zero(&bv);
        let log_defined = if b_zero == Some(true) {
            Some(false)
        } else {
            crate::assume::fuzzy_and([finite(&bv), crate::assume::fuzzy_not(b_zero)])
        };
        match log_defined {
            Some(false) => return Ok(Some(false)),
            None => return Ok(None),
            Some(true) => {}
        }
        if exp_merom != Some(true) {
            return Ok(exp_merom);
        }
        Ok(finite(&self.subs1(ex, x, a)?))
    }
    fn function_is_meromorphic(
        &self,
        e: &Expr,
        f: Option<Func>,
        args: &[Expr],
        x: &Expr,
        a: &Expr,
    ) -> Result<Option<bool>> {
        if matches!(f, Some(Func::Min | Func::Max)) {
            return Ok(if e == x || !self.has_free(e, x) {
                Some(true)
            } else {
                None
            });
        }
        if matches!(f, Some(Func::Piecewise)) {
            return self.piecewise_is_meromorphic(args, x, a);
        }
        if matches!(f, Some(Func::Lowergamma | Func::Uppergamma)) {
            // lowergamma._eval_is_meromorphic
            let (s, z) = (&args[0], &args[1]);
            let m = crate::assume::fuzzy_and([
                self.eval_is_meromorphic(z, x, a)?,
                self.eval_is_meromorphic(s, x, a)?,
            ]);
            if m != Some(true) {
                return Ok(m);
            }
            let z0 = self.subs1(z, x, a)?;
            if facts(s).integer() == Some(true) {
                return Ok(crate::assume::fuzzy_and([positive(s), finite(&z0)]));
            }
            let s0 = self.subs1(s, x, a)?;
            return Ok(crate::assume::fuzzy_and([
                finite(&s0),
                finite(&z0),
                crate::assume::fuzzy_not(zero(&z0)),
            ]));
        }
        if let Some(f) = f.filter(|f| f.is_bessel()) {
            // BesselBase._eval_is_meromorphic
            let zm = if self.has_free(&args[0], x) {
                None
            } else {
                self.eval_is_meromorphic(&args[1], x, a)?
            };
            return self.special_fn_is_meromorphic(f, args, x, a, zm);
        }
        if args.is_empty() {
            return Ok(Some(true));
        }
        if matches!(f, Some(Func::Hyper | Func::Meijerg)) {
            // The leading arguments are lists of parameters, not
            // expressions of their own, and the last one is the argument.
            return Ok(if self.has_free(e, x) {
                None
            } else {
                Some(true)
            });
        }
        if args[1..].iter().any(|t| has(t, x)) {
            return Ok(Some(false));
        }
        if self.eval_is_meromorphic(&args[0], x, a)? != Some(true) {
            return Ok(None);
        }
        let av = self.subs1(&args[0], x, a)?;
        let singular = match f {
            Some(f) => self.is_singular(f, &av)?,
            None => None,
        };
        Ok(crate::assume::fuzzy_not(singular))
    }
    fn piecewise_is_meromorphic(&self, args: &[Expr], x: &Expr, a: &Expr) -> Result<Option<bool>> {
        if facts(a).real() != Some(true) {
            return Ok(None);
        }
        let t = self.boolean(true);
        for pair in args {
            let (pe, c) = (&pair.args()[0], &pair.args()[1]);
            let cond = self.subs1(c, x, a)?;
            if matches!(cond.node(), Node::Compound(k, _) if k.is_relational()) {
                return Ok(None);
            }
            if *c != t && self.condition_boundary_contains(c, a)? {
                return Ok(None);
            }
            if truthy(&cond) {
                return self.eval_is_meromorphic(pe, x, a);
            }
        }
        Ok(None)
    }
    fn condition_boundary_contains(&self, c: &Expr, a: &Expr) -> Result<bool> {
        let boundary = self.set_boundary(&self.as_set(c)?)?;
        let r = self.set_contains(&boundary, a)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(crate::Error::Type("did not evaluate to a bool".into())),
        }
    }
    fn is_singular(&self, f: Func, a: &Expr) -> Result<Option<bool>> {
        use Func::*;
        let i = self.imaginary_unit();
        let ss: Vec<Expr> = match f {
            Re | Im | Sign | Abs | Arg | Conjugate => return Ok(Some(true)),
            Exp | ExpPolar | Sin | Cos | Tan | Cot | Sec | Csc | Sinc | Gamma => vec![self.zoo()],
            Log => vec![self.zero(), self.zoo()],
            Asin | Acos | Asec | Acsc | Atan2 => {
                vec![self.one(), self.int(-1), self.zero(), self.zoo()]
            }
            Atan | Acot => vec![i.clone(), self.neg_(&i)],
            _ => return Ok(None),
        };
        let mut vals = vec![];
        for s in ss {
            vals.push(if is_special(&s, Special::ComplexInfinity) {
                infinite(a)
            } else {
                zero(&self.sub_r(a, &s)?)
            });
        }
        Ok(crate::assume::fuzzy_or(vals))
    }
}
