use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplifyFloatingContext {
    /// `nfloat(expr, n, exponent=False)`: numbers as Floats of `n` digits,
    /// except in exponents.
    fn nfloat(&self, e: &Expr, n: i64) -> Result<Expr>;
    /// `nfloat(expr, n, exponent)`.
    fn nfloat_opts(&self, e: &Expr, n: i64, exponent: bool) -> Result<Expr>;
}

impl SimplifyFloatingContext for crate::Context {
    fn nfloat(&self, e: &Expr, n: i64) -> Result<Expr> {
        self.nfloat_opts(e, n, false)
    }
    fn nfloat_opts(&self, e: &Expr, n: i64, exponent: bool) -> Result<Expr> {
        use crate::build::evalf::EvalfOptions;
        use crate::number::Number;
        let ev = |x: &Expr| -> Result<Expr> {
            // nfloat calls the object's `n`, not the general evaluator.
            // Non-atomic Boolean functions do not inherit EvalfMixin.
            // Relationals are processed elementwise before this call.
            if matches!(x.node(), Node::Compound(k, _) if k.is_boolean() && !k.is_relational()) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'n'",
                    crate::order::class_name(x)
                )));
            }
            self.evalf(x, n, &EvalfOptions::default())
                .map_err(|err| unsupported(&format!("nfloat: {err:?}")))
        };
        let prec = crate::build::evalf::dps_to_prec(n);
        let to_float = |x: &Expr| -> Result<Expr> {
            match x.as_number() {
                Some(num) => Ok(self.number(Number::Float(num.to_float(prec)))),
                None => Err(unsupported("nfloat of an infinity")),
            }
        };
        // an iterable (a Tuple, or the ExprCondPair of a Piecewise): each
        // element
        if let Node::Compound(Compound::Tuple | Compound::ExprCondPair, a) = e.node() {
            let args = a
                .iter()
                .map(|x| self.nfloat_opts(x, n, exponent))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(e.node(), args);
        }
        if let Node::Number(_) = e.node() {
            return to_float(e);
        }
        if crate::assume::is_number(e) {
            let rv = ev(e)?;
            if rv.as_number().is_some() {
                return to_float(&ev(&rv)?);
            }
            return Ok(rv);
        }
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        if let Node::Compound(k, _) = e.node() {
            if k.is_relational() {
                let args = sympy_args(e)
                    .iter()
                    .map(|a| self.nfloat_opts(a, n, exponent))
                    .collect::<Result<Vec<_>>>()?;
                return self.rebuild(e.node(), args);
            }
        }
        // RootOf instances, which don't like their exponents replaced with
        // Dummies, are evaluated first (SymPy issue 6393).
        let mut roots = crate::hash::ExprMap::default();
        for p in post_order(std::slice::from_ref(e)) {
            if matches!(p.node(), Node::Compound(Compound::CRootOf, _)) && !roots.contains_key(&p) {
                let v = ev(&p)?;
                roots.insert(p, v);
            }
        }
        let e = &self.xreplace_one(e, &roots);
        if exponent {
            // `Pow._eval_evalf` keeps Integer exponents: make them Floats.
            let rv = ev(e)?;
            let rv = self.nfloat_int_exponents(&rv, prec);
            return self.nfloat_functions(&rv, n, exponent);
        }
        // Pows get dummy exponents while evaluating.
        let mut reps = crate::hash::ExprMap::default();
        let mut back = crate::hash::ExprMap::default();
        let mut seen = crate::hash::ExprSet::default();
        for p in post_order(std::slice::from_ref(e)) {
            if let Node::Pow([b, x]) = p.node() {
                if seen.insert(p.clone()) {
                    let d = self.dummy(None, &[], None)?;
                    reps.insert(p.clone(), self.pow_(b, &d));
                    back.insert(d, x.clone());
                }
            }
        }
        let rv = self.xreplace_one(e, &reps);
        let rv = ev(&rv)?;
        let rv = self.xreplace_one(&rv, &back);
        self.nfloat_functions(&rv, n, exponent)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplifyFloatingContextInternal {
    /// `rv.xreplace(Transform(lambda x: x.func(*nfloat(x.args)), is_function))`.
    fn nfloat_functions(&self, e: &Expr, n: i64, exponent: bool) -> Result<Expr>;
    /// `rv.xreplace(Transform(lambda x: Pow(x.base, Float(x.exp, n)),
    /// lambda x: x.is_Pow and x.exp.is_Integer))`: top down, a replaced
    /// power not entered.
    fn nfloat_int_exponents(&self, e: &Expr, prec: i64) -> Expr;
}

impl SimplifyFloatingContextInternal for crate::Context {
    fn nfloat_functions(&self, e: &Expr, n: i64, exponent: bool) -> Result<Expr> {
        // `Min`/`Max` are `Application`s, not `Function`s.
        if let Node::Func(f, _) = e.node()
            && !matches!(f, crate::expr::Func::Min | crate::expr::Func::Max)
        {
            let args = sympy_args(e)
                .iter()
                .map(|a| self.nfloat_opts(a, n, exponent))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(e.node(), args);
        }
        let args = sympy_args(e);
        if args.is_empty() {
            return Ok(e.clone());
        }
        let new = args
            .iter()
            .map(|a| self.nfloat_functions(a, n, exponent))
            .collect::<Result<Vec<_>>>()?;
        if new == args {
            return Ok(e.clone());
        }
        self.rebuild(e.node(), new)
    }
    fn nfloat_int_exponents(&self, e: &Expr, prec: i64) -> Expr {
        use crate::number::Number;
        if let Node::Pow([b, x]) = e.node()
            && let Some(num @ Number::Integer(_)) = x.as_number()
        {
            return self.pow_(b, &self.number(Number::Float(num.to_float(prec))));
        }
        let args = e.args();
        if args.is_empty() {
            return e.clone();
        }
        let new: Vec<Expr> = args
            .iter()
            .map(|a| self.nfloat_int_exponents(a, prec))
            .collect();
        if new.as_slice() == args {
            return e.clone();
        }
        self.rebuild(e.node(), new).unwrap_or_else(|_| e.clone())
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_15.rs"));
