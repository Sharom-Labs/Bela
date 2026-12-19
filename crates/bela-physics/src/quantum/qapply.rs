//! `qapply` (`qapply.py`): apply the operators in an expression to the
//! states they act on.
#[allow(unused_imports)]
use crate::prelude::*;

use super::qexpr::is_not_implemented;
use super::registry::{Opts, QArg, QRole, is, opt};
use crate::assume::commutes;
use crate::error::Error;
use crate::kind::Kind;
use crate::order::{args_cnc, sympy_args};
use crate::{Compound, Expr, Node, Result};

fn flag(opts: &Opts, key: &str, default: bool) -> bool {
    match opt(opts, key) {
        Some(QArg::Bool(b)) => *b,
        Some(QArg::None) => false,
        Some(QArg::Int(i)) => *i != 0,
        Some(_) => true,
        None => default,
    }
}

fn is_sum(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Sum, _))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumQapplyContext {
    /// `qapply(e, **options)`; a level of SymPy's Python recursion
    /// (`RecursionError` when it runs too deep).
    fn qapply(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
}

impl QuantumQapplyContext for crate::Context {
    fn qapply(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        crate::recursion::nested(|| self.qapply_level(e, opts))?
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumQapplyContextInternal {
    /// `e.replace(cls, lambda *args: cls(*args).doit())` for the inner
    /// products (or the sums).
    fn q_replace_doit(&self, e: &Expr, sums: bool) -> Result<Expr>;
    fn qapply_level(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
    /// `qapply_Mul(e, **options)`.
    fn qapply_mul(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
    fn qapply_mul_level(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
}

impl QuantumQapplyContextInternal for crate::Context {
    fn q_replace_doit(&self, e: &Expr, sums: bool) -> Result<Expr> {
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        let args = e
            .args()
            .iter()
            .map(|a| self.q_replace_doit(a, sums))
            .collect::<Result<Vec<_>>>()?;
        let rebuilt = if args.as_slice() == e.args() {
            e.clone()
        } else {
            self.rebuild(e.node(), args)?
        };
        if sums {
            if is_sum(&rebuilt) {
                return self.doit(&rebuilt);
            }
        } else if is(&rebuilt, QRole::InnerProduct) {
            return self.inner_product_doit(&rebuilt);
        }
        Ok(rebuilt)
    }
    fn qapply_level(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        let ip_doit = flag(opts, "ip_doit", true);
        let sum_doit = flag(opts, "sum_doit", false);
        let dagger = flag(opts, "dagger", false);
        if crate::kind::kind(e) == Kind::Number {
            return if ip_doit {
                self.q_replace_doit(e, false)
            } else {
                Ok(e.clone())
            };
        }
        let e = self.q_expand_hints(e, &["commutator", "tensorproduct"])?;
        if is(&e, QRole::KetBase) {
            return Ok(e);
        }
        match e.node() {
            Node::Add(_) => {
                let mut result = self.zero();
                for a in sympy_args(&e) {
                    result = self.add_(vec![result, self.qapply(&a, opts)?]);
                }
                return self.expand(&result);
            }
            // A density operator: its states applied.
            _ if is(&e, QRole::Density) => {
                let args = e
                    .args()
                    .iter()
                    .map(|p| {
                        let a = p.args();
                        self.tuple(&[self.qapply(&a[0], opts)?, a[1].clone()])
                    })
                    .collect::<Result<Vec<_>>>()?;
                return self.q_role_new(QRole::Density, args);
            }
            _ if is(&e, QRole::TensorProduct) => {
                let args = e
                    .args()
                    .iter()
                    .map(|t| self.qapply(t, opts))
                    .collect::<Result<Vec<_>>>()?;
                return self.q_role_new(QRole::TensorProduct, args);
            }
            Node::Compound(Compound::Sum, a) => {
                let f = self.qapply(&a[0], opts)?;
                let mut args = vec![f];
                args.extend(a[1..].iter().cloned());
                let result = self.rebuild(e.node(), args)?;
                return if sum_doit {
                    self.q_replace_doit(&result, true)
                } else {
                    Ok(result)
                };
            }
            Node::Pow([b, x]) => {
                let b = self.qapply(b, opts)?;
                return Ok(self.pow_(&b, x));
            }
            Node::Mul(_) => {
                let (c, nc) = args_cnc(&e);
                let c_mul = self.mul_(c);
                let nc_mul = self.mul_(nc.clone());
                let mut result = if nc.is_empty() {
                    c_mul
                } else if matches!(nc_mul.node(), Node::Mul(_)) {
                    self.mul_(vec![c_mul, self.qapply_mul(&nc_mul, opts)?])
                } else {
                    self.mul_(vec![c_mul, self.qapply(&nc_mul, opts)?])
                };
                if result == e && dagger {
                    let d = self.q_dagger(&e)?;
                    result = self.q_dagger(&self.qapply_mul(&d, opts)?)?;
                }
                if ip_doit {
                    result = self.q_replace_doit(&result, false)?;
                }
                if sum_doit {
                    result = self.q_replace_doit(&result, true)?;
                }
                return Ok(result);
            }
            _ => {}
        }
        Ok(e)
    }
    fn qapply_mul(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        crate::recursion::nested(|| self.qapply_mul_level(e, opts))?
    }
    fn qapply_mul_level(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        let mut args = sympy_args(e);
        let mut extra = self.one();
        if args.len() <= 1 || !matches!(e.node(), Node::Mul(_)) {
            return Ok(e.clone());
        }
        let mut rhs = args.pop().unwrap();
        let mut lhs = args.pop().unwrap();
        let wf = |x: &Expr| is(x, QRole::Wavefunction);
        if (!wf(&rhs) && commutes(&rhs)) || (!wf(&lhs) && commutes(&lhs)) {
            return Ok(e.clone());
        }
        if let Node::Pow([b, x]) = lhs.node()
            && matches!(x.as_number(), Some(crate::number::Number::Integer(_)))
        {
            args.push(self.pow_(b, &self.sub_(x, &self.one())));
            lhs = b.clone();
        }
        if is(&lhs, QRole::OuterProduct) {
            args.push(lhs.args()[0].clone());
            lhs = lhs.args()[1].clone();
        }
        if is(&rhs, QRole::OuterProduct) {
            extra = rhs.args()[1].clone();
            rhs = rhs.args()[0].clone();
        }
        let mul = |v: Vec<Expr>| self.mul_(v);
        if is(&lhs, QRole::Commutator) || is(&lhs, QRole::AntiCommutator) {
            let comm = self.commutator_doit(&lhs, true)?;
            if let Node::Add(_) = comm.node() {
                let ca = sympy_args(&comm);
                let mut a1 = args.clone();
                a1.extend([ca[0].clone(), rhs.clone()]);
                let mut a2 = args.clone();
                a2.extend([ca[1].clone(), rhs.clone()]);
                let s = self.add_(vec![mul(a1), mul(a2)]);
                return Ok(mul(vec![self.qapply(&s, opts)?, extra]));
            }
            let m = mul(vec![mul(args), comm, rhs]);
            return Ok(mul(vec![self.qapply(&m, opts)?, extra]));
        }
        let tp_ok = |t: &Expr| {
            is(t, QRole::TensorProduct)
                && t.args().iter().all(|a| {
                    is(a, QRole::Operator)
                        || is(a, QRole::State)
                        || matches!(a.node(), Node::Mul(_) | Node::Pow(_))
                        || a.is_one()
                })
        };
        if tp_ok(&lhs) && tp_ok(&rhs) && lhs.args().len() == rhs.args().len() {
            let parts = lhs
                .args()
                .iter()
                .zip(rhs.args())
                .map(|(l, r)| self.qapply(&mul(vec![l.clone(), r.clone()]), opts))
                .collect::<Result<Vec<_>>>()?;
            let tp = self.q_role_new(QRole::TensorProduct, parts)?;
            let result = self.q_expand_hints(&tp, &["tensorproduct"])?;
            return Ok(mul(vec![self.qapply_mul(&mul(args), opts)?, result, extra]));
        }
        if is_sum(&rhs) {
            if is_sum(&lhs) {
                let lv: Vec<Expr> = lhs.args()[1..]
                    .iter()
                    .map(|l| l.args()[0].clone())
                    .collect();
                let rv: Vec<Expr> = rhs.args()[1..]
                    .iter()
                    .map(|l| l.args()[0].clone())
                    .collect();
                if lv.iter().any(|v| rv.contains(v)) {
                    return Err(Error::InvalidArgument(
                        "Duplicated dummy indices in separate sums in qapply.".into(),
                    ));
                }
                let f = self.qapply(
                    &mul(vec![lhs.args()[0].clone(), rhs.args()[0].clone()]),
                    opts,
                )?;
                let mut sa = vec![f];
                sa.extend(lhs.args()[1..].iter().cloned());
                sa.extend(rhs.args()[1..].iter().cloned());
                let result = self.rebuild(rhs.node(), sa)?;
                return self.qapply_mul(&mul(vec![mul(args), result]), opts);
            }
            let f = self.qapply(&mul(vec![lhs.clone(), rhs.args()[0].clone()]), opts)?;
            let mut sa = vec![f];
            sa.extend(rhs.args()[1..].iter().cloned());
            let result = self.rebuild(rhs.node(), sa)?;
            return self.qapply_mul(&mul(vec![mul(args), result]), opts);
        }
        if is_sum(&lhs) {
            let f = self.qapply(&mul(vec![lhs.args()[0].clone(), rhs.clone()]), opts)?;
            let mut sa = vec![f];
            sa.extend(lhs.args()[1..].iter().cloned());
            let result = self.rebuild(lhs.node(), sa)?;
            return self.qapply_mul(&mul(vec![mul(args), result]), opts);
        }
        let mut result: Option<Expr> = None;
        match self.q_method(&lhs, "_apply_operator", &[QArg::Expr(rhs.clone())], opts) {
            Some(Ok(QArg::Expr(x))) => result = Some(x),
            Some(Err(err)) if !is_not_implemented(&err) => return Err(err),
            _ => {}
        }
        if result.is_none() {
            match self.q_method(
                &rhs,
                "_apply_from_right_to",
                &[QArg::Expr(lhs.clone())],
                opts,
            ) {
                Some(Ok(QArg::Expr(x))) => result = Some(x),
                Some(Err(err)) if !is_not_implemented(&err) => return Err(err),
                _ => {}
            }
        }
        if result.is_none() && is(&lhs, QRole::BraBase) && is(&rhs, QRole::KetBase) {
            result = Some(self.q_role_new(QRole::InnerProduct, vec![lhs.clone(), rhs.clone()])?);
        }
        match result {
            None => {
                if args.is_empty() {
                    Ok(e.clone())
                } else {
                    let mut a = args;
                    a.push(lhs);
                    Ok(mul(vec![self.qapply_mul(&mul(a), opts)?, rhs, extra]))
                }
            }
            Some(r) if is(&r, QRole::InnerProduct) => {
                Ok(mul(vec![r, self.qapply_mul(&mul(args), opts)?, extra]))
            }
            Some(r) => Ok(mul(vec![
                self.qapply(&mul(vec![mul(args), r]), opts)?,
                extra,
            ])),
        }
    }
}
