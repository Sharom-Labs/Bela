//! Daggers, inner and outer products, commutators and anticommutators
//! (`dagger.py`, `innerproduct.py`, `operator.py`, `commutator.py`,
//! `anticommutator.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::qexpr::{class_of, is_not_implemented};
use super::registry::{Opts, QArg, QRole, info, is, user_call};
use crate::display::to_str;
use crate::error::Error;
use crate::opaque::OpaqueClass;
use crate::order::args_cnc;
use crate::{Context, Expr, Func, Node, Result};

/// Quantum `Mul._from_args`: retain the supplied noncommutative factor order.
pub fn mul_from_args(c: &Context, args: Vec<Expr>) -> Expr {
    match args.len() {
        0 => c.one(),
        1 => args.into_iter().next().unwrap(),
        _ => c.raw_mul(args),
    }
}

/// The class of a built-in role (for callers outside the module).
pub fn role_class(role: QRole) -> Result<OpaqueClass> {
    class_of(role)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumOpsContext {
    /// `Dagger(e)`: `e.adjoint()`.
    fn q_dagger(&self, e: &Expr) -> Result<Expr>;
    /// `op.inverse()` (`_eval_inverse`).
    fn q_inverse(&self, e: &Expr) -> Result<Expr>;
    /// `InnerProduct.doit()`.
    fn inner_product_doit(&self, e: &Expr) -> Result<Expr>;
    /// Evaluate the ket/bra hooks with the caller's hints, in source order.
    fn inner_product_doit_hints(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
    /// `Commutator.doit()` / `AntiCommutator.doit()`.
    fn commutator_doit(&self, e: &Expr, deep: bool) -> Result<Expr>;
    /// `Commutator.doit(**hints)` / `AntiCommutator.doit(**hints)`: the
    /// hints go to `_eval_commutator` (`independent=True`, ...).
    fn commutator_doit_hints(&self, e: &Expr, deep: bool, hints: &Opts) -> Result<Expr>;
    /// `Commutator._eval_expand_commutator()`.
    fn commutator_expand(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumOpsContext for crate::Context {
    fn q_dagger(&self, e: &Expr) -> Result<Expr> {
        self.func(Func::Adjoint, std::slice::from_ref(e))
    }
    fn q_inverse(&self, e: &Expr) -> Result<Expr> {
        let Some(i) = info(e) else {
            return Ok(self.pow_(e, &self.integer(-1)));
        };
        let recv = QArg::Expr(e.clone());
        if let Some(r) = user_call(&i, &recv, "_eval_inverse", &[], &Opts::new()) {
            return r?
                .expr()
                .cloned()
                .ok_or_else(|| Error::Type("_eval_inverse".into()));
        }
        for r in &i.roles {
            match r {
                QRole::Rotation => return self.rotation_inverse(e),
                QRole::IdentityOperator => return Ok(e.clone()),
                QRole::HermitianOperator if i.is(QRole::UnitaryOperator) => return Ok(e.clone()),
                QRole::QFT | QRole::IQFT => return self.fourier_inverse(e, *r),
                QRole::CGate => match self.cgate_inverse(e)? {
                    Some(r) => return Ok(r),
                    None => break,
                },
                QRole::HermitianOperator | QRole::Operator => break,
                _ => {}
            }
        }
        Ok(self.pow_(e, &self.integer(-1)))
    }
    fn inner_product_doit(&self, e: &Expr) -> Result<Expr> {
        self.inner_product_doit_hints(e, &Opts::new())
    }
    fn inner_product_doit_hints(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        let (bra, ket) = (&e.args()[0], &e.args()[1]);
        let first = self.q_method(ket, "_eval_innerproduct", &[QArg::Expr(bra.clone())], opts);
        let r = match first {
            Some(Ok(r)) => Some(r),
            Some(Err(err)) if !is_not_implemented(&err) => return Err(err),
            _ => {
                let bd = self.q_dual(bra)?;
                let kd = self.q_dual(ket)?;
                match self.q_method(&bd, "_eval_innerproduct", &[QArg::Expr(kd)], opts) {
                    Some(Ok(QArg::Expr(x))) => Some(QArg::Expr(self.conjugate_(&x))),
                    Some(Ok(_)) => None,
                    Some(Err(err)) if !is_not_implemented(&err) => return Err(err),
                    _ => None,
                }
            }
        };
        match r {
            Some(QArg::Expr(x)) => Ok(x),
            _ => Ok(e.clone()),
        }
    }
    fn commutator_doit(&self, e: &Expr, deep: bool) -> Result<Expr> {
        self.commutator_doit_hints(e, deep, &Opts::new())
    }
    fn commutator_doit_hints(&self, e: &Expr, deep: bool, hints: &Opts) -> Result<Expr> {
        let anti = is(e, QRole::AntiCommutator);
        let (a, b) = (&e.args()[0], &e.args()[1]);
        let name = if anti {
            "_eval_anticommutator"
        } else {
            "_eval_commutator"
        };
        let opts = hints.clone();
        if is(a, QRole::Operator) && is(b, QRole::Operator) {
            let comm = match self.q_method(a, name, &[QArg::Expr(b.clone())], &opts) {
                Some(Ok(QArg::Expr(x))) => Some(x),
                Some(Ok(_)) => None,
                Some(Err(err)) if !is_not_implemented(&err) => return Err(err),
                _ => match self.q_method(b, name, &[QArg::Expr(a.clone())], &opts) {
                    Some(Ok(QArg::Expr(x))) => Some(if anti {
                        x
                    } else {
                        self.mul_(vec![self.integer(-1), x])
                    }),
                    Some(Ok(_)) => None,
                    Some(Err(err)) if !is_not_implemented(&err) => return Err(err),
                    _ => None,
                },
            };
            if let Some(c) = comm {
                return self.q_doit(&c, deep);
            }
        }
        let ab = self.mul_(vec![a.clone(), b.clone()]);
        let ba = self.mul_(vec![b.clone(), a.clone()]);
        let r = if anti {
            self.add_(vec![ab, ba])
        } else {
            self.sub_(&ab, &ba)
        };
        self.q_doit(&r, deep)
    }
    fn commutator_expand(&self, e: &Expr) -> Result<Expr> {
        let class = match e.node() {
            Node::Opaque(c, _) => c.clone(),
            _ => return Ok(e.clone()),
        };
        let (a, b) = (&e.args()[0], &e.args()[1]);
        let comm = |x: &Expr, y: &Expr| -> Result<Expr> {
            let c = self.commutator(&class, &[x.clone(), y.clone()], false)?;
            if is(&c, QRole::Commutator) {
                self.commutator_expand(&c)
            } else {
                Ok(c)
            }
        };
        let args = crate::order::sympy_args;
        match (a.node(), b.node()) {
            (Node::Add(_), _) => {
                let terms = args(a)
                    .iter()
                    .map(|t| comm(t, b))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.add_(terms))
            }
            (_, Node::Add(_)) => {
                let terms = args(b)
                    .iter()
                    .map(|t| comm(a, t))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.add_(terms))
            }
            (Node::Mul(_), _) => {
                let f = args(a);
                let x = f[0].clone();
                let y = self.mul_(f[1..].to_vec());
                let c1 = comm(&y, b)?;
                let c2 = comm(&x, b)?;
                Ok(self.add_(vec![self.mul_(vec![x, c1]), self.mul_(vec![c2, y])]))
            }
            (_, Node::Mul(_)) => {
                let f = args(b);
                let x = f[0].clone();
                let y = self.mul_(f[1..].to_vec());
                let c1 = comm(a, &x)?;
                let c2 = comm(a, &y)?;
                Ok(self.add_(vec![self.mul_(vec![c1, y]), self.mul_(vec![x, c2])]))
            }
            (Node::Pow(_), _) => self.commutator_expand_pow(e, a, b, 1),
            (_, Node::Pow(_)) => self.commutator_expand_pow(e, b, a, -1),
            _ => Ok(e.clone()),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumOpsContextInternal {
    /// `e._eval_adjoint()` of a quantum object (`None` for an unevaluated
    /// `Dagger`); `None` too for a node that isn't one.
    fn q_eval_adjoint(&self, e: &Expr) -> Option<Result<Expr>>;
    /// `e._eval_conjugate()` of a quantum object.
    fn q_eval_conjugate(&self, e: &Expr) -> Option<Result<Expr>>;
    /// `e._eval_power(exp)` of a quantum object, `None` for a plain
    /// power.
    fn q_eval_power(&self, e: &Expr, exp: &Expr) -> Option<Expr>;
    /// `OuterProduct(ket, bra)`.
    fn outer_product(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// `InnerProduct(bra, ket)`.
    fn inner_product(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// `Commutator(a, b)` (or `AntiCommutator(a, b)`).
    fn commutator(&self, class: &OpaqueClass, args: &[Expr], anti: bool) -> Result<Expr>;
    /// `Commutator.eval(a, b)`.
    fn commutator_eval(
        &self,
        class: &OpaqueClass,
        a: &Expr,
        b: &Expr,
        anti: bool,
    ) -> Result<Option<Expr>>;
    /// `e.doit(**hints)`.
    fn q_doit(&self, e: &Expr, _deep: bool) -> Result<Expr>;
    /// `Commutator._expand_pow(A, B, sign)`.
    fn commutator_expand_pow(&self, e: &Expr, a: &Expr, b: &Expr, sign: i64) -> Result<Expr>;
    /// `n.doit()` of a quantum node, its arguments `args` done.
    fn q_doit_node(&self, n: &Expr, args: Vec<Expr>) -> Result<Expr>;
}

impl QuantumOpsContextInternal for crate::Context {
    fn q_eval_adjoint(&self, e: &Expr) -> Option<Result<Expr>> {
        let i = info(e)?;
        let recv = QArg::Expr(e.clone());
        if let Some(r) = user_call(&i, &recv, "_eval_adjoint", &[], &Opts::new()) {
            return match r {
                Ok(QArg::Expr(x)) => Some(Ok(x)),
                Ok(_) => None,
                Err(err) => Some(Err(err)),
            };
        }
        let a = e.args();
        let dag = |x: &Expr| self.q_dagger(x);
        let r = (|| -> Result<Option<Expr>> {
            for r in &i.roles {
                return Ok(Some(match r {
                    QRole::SigmaX
                    | QRole::SigmaY
                    | QRole::SigmaZ
                    | QRole::SigmaMinus
                    | QRole::SigmaPlus => self.sigma_adjoint(e).unwrap()?,
                    QRole::IdentityOperator => e.clone(),
                    // `Expr._eval_adjoint`: the transpose (itself) of the
                    // conjugate.
                    QRole::Wavefunction => self.wavefunction_conjugate(e)?,
                    QRole::FermionOp => self.fermion_adjoint(e)?,
                    QRole::BosonOp => self.boson_adjoint(e)?,
                    QRole::RaisingOp | QRole::LoweringOp => self.sho_adjoint(*r, e).unwrap()?,
                    // `self._eval_inverse()`
                    QRole::UnitaryOperator => self.q_inverse(e)?,
                    QRole::StateBase => self.q_dual(e)?,
                    QRole::OuterProduct => {
                        self.q_role_new(QRole::OuterProduct, vec![dag(&a[1])?, dag(&a[0])?])?
                    }
                    QRole::TensorProduct => {
                        let args = a.iter().map(dag).collect::<Result<Vec<_>>>()?;
                        self.q_role_new(QRole::TensorProduct, args)?
                    }
                    QRole::Commutator => {
                        self.q_role_new(QRole::Commutator, vec![dag(&a[1])?, dag(&a[0])?])?
                    }
                    QRole::AntiCommutator => {
                        self.q_role_new(QRole::AntiCommutator, vec![dag(&a[0])?, dag(&a[1])?])?
                    }
                    QRole::InnerProduct => {
                        self.q_role_new(QRole::InnerProduct, vec![dag(&a[1])?, dag(&a[0])?])?
                    }
                    _ => continue,
                }));
            }
            Ok(None)
        })();
        match r {
            Ok(Some(x)) => Some(Ok(x)),
            Ok(None) => None,
            Err(err) => Some(Err(err)),
        }
    }
    fn q_eval_conjugate(&self, e: &Expr) -> Option<Result<Expr>> {
        let i = info(e)?;
        if i.is(QRole::Wavefunction) && !i.defines("_eval_conjugate") {
            return Some(self.wavefunction_conjugate(e));
        }
        if i.role() == QRole::InnerProduct || i.is(QRole::InnerProduct) {
            let a = e.args();
            return Some((|| {
                self.q_role_new(
                    QRole::InnerProduct,
                    vec![self.q_dagger(&a[1])?, self.q_dagger(&a[0])?],
                )
            })());
        }
        None
    }
    fn q_eval_power(&self, e: &Expr, exp: &Expr) -> Option<Expr> {
        let i = info(e)?;
        if i.is(QRole::IdentityOperator) {
            return Some(e.clone());
        }
        if i.is(QRole::FermionOp) {
            return match self.fermion_power(e, exp)? {
                Ok(r) => Some(r),
                Err(err) => {
                    crate::build::defer_error(err);
                    Some(self.nan())
                }
            };
        }
        if i.is(QRole::HermitianOperator) && i.is(QRole::UnitaryOperator) {
            use crate::assume::{Fact, ask};
            if ask(exp, Fact::Even) == Some(true) {
                return Some(self.one());
            }
            if ask(exp, Fact::Odd) == Some(true) {
                return Some(e.clone());
            }
            return None;
        }
        if i.is(QRole::CGate) {
            return self.cgate_power(e, exp);
        }
        if i.is(QRole::SigmaOpBase) {
            return self.sigma_power(e, exp);
        }
        None
    }
    fn outer_product(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        if args.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "2 parameters expected, got {}",
                args.len()
            )));
        }
        let ket_expr = self.expand(&args[0])?;
        let bra_expr = self.expand(&args[1])?;
        let is_mul = |e: &Expr| matches!(e.node(), Node::Mul(_));
        let is_add = |e: &Expr| matches!(e.node(), Node::Add(_));
        if (is(&ket_expr, QRole::KetBase) || is_mul(&ket_expr))
            && (is(&bra_expr, QRole::BraBase) || is_mul(&bra_expr))
        {
            let (ket_c, kets) = args_cnc(&ket_expr);
            let (bra_c, bras) = args_cnc(&bra_expr);
            if kets.len() != 1 || !is(&kets[0], QRole::KetBase) {
                return Err(Error::Type(format!(
                    "KetBase subclass expected, got: {}",
                    to_str(&self.mul_(kets))
                )));
            }
            if bras.len() != 1 || !is(&bras[0], QRole::BraBase) {
                return Err(Error::Type(format!(
                    "BraBase subclass expected, got: {}",
                    to_str(&self.mul_(bras))
                )));
            }
            let ki = info(&kets[0]).unwrap();
            let bi = info(&bras[0]).unwrap();
            if self.q_dual_class(&ki)? != bi.class {
                return Err(Error::Type(format!(
                    "ket and bra are not dual classes: <class '{}'>, <class '{}'>",
                    ki.name(),
                    bi.name()
                )));
            }
            let obj = self.q_raw(class, vec![kets[0].clone(), bras[0].clone()])?;
            let mut c = ket_c;
            c.extend(bra_c);
            return Ok(self.mul_(vec![self.mul_(c), obj]));
        }
        let mut terms = vec![];
        let op = |k: &Expr, b: &Expr| self.outer_product(class, &[k.clone(), b.clone()]);
        if is_add(&ket_expr) && is_add(&bra_expr) {
            for k in crate::order::sympy_args(&ket_expr) {
                for b in crate::order::sympy_args(&bra_expr) {
                    terms.push(op(&k, &b)?);
                }
            }
        } else if is_add(&ket_expr) {
            for k in crate::order::sympy_args(&ket_expr) {
                terms.push(op(&k, &bra_expr)?);
            }
        } else if is_add(&bra_expr) {
            for b in crate::order::sympy_args(&bra_expr) {
                terms.push(op(&ket_expr, &b)?);
            }
        } else {
            return Err(Error::Type(format!(
                "Expected ket and bra expression, got: {}, {}",
                to_str(&ket_expr),
                to_str(&bra_expr)
            )));
        }
        Ok(self.add_(terms))
    }
    fn inner_product(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let [bra, ket] = args else {
            return Err(Error::Type("InnerProduct takes a bra and a ket".into()));
        };
        if !is(ket, QRole::KetBase) {
            return Err(Error::Type(format!(
                "KetBase subclass expected, got: {}",
                to_str(ket)
            )));
        }
        if !is(bra, QRole::BraBase) {
            return Err(Error::Type(format!(
                "BraBase subclass expected, got: {}",
                to_str(ket)
            )));
        }
        self.q_raw(class, vec![bra.clone(), ket.clone()])
    }
    fn commutator(&self, class: &OpaqueClass, args: &[Expr], anti: bool) -> Result<Expr> {
        let [a, b] = args else {
            return Err(Error::Type(format!(
                "__new__() takes 3 positional arguments but {} were given",
                args.len() + 1
            )));
        };
        if let Some(r) = self.commutator_eval(class, a, b, anti)? {
            return Ok(r);
        }
        self.q_raw(class, vec![a.clone(), b.clone()])
    }
    fn commutator_eval(
        &self,
        class: &OpaqueClass,
        a: &Expr,
        b: &Expr,
        anti: bool,
    ) -> Result<Option<Expr>> {
        use crate::assume::commutes;
        if a.is_zero() || b.is_zero() {
            return Ok(Some(self.zero()));
        }
        if a == b {
            return Ok(Some(if anti {
                self.mul_(vec![self.integer(2), self.pow_(a, &self.integer(2))])
            } else {
                self.zero()
            }));
        }
        if commutes(a) || commutes(b) {
            return Ok(Some(if anti {
                // `Integer(2)*a*b`: `2*a` first (which distributes over a
                // sum), then times `b`.
                self.mul_(vec![self.mul_(vec![self.integer(2), a.clone()]), b.clone()])
            } else {
                self.zero()
            }));
        }
        let (ca, nca) = args_cnc(a);
        let (cb, ncb) = args_cnc(b);
        let mut c = ca;
        c.extend(cb);
        if !c.is_empty() {
            let inner = self.commutator(
                class,
                &[mul_from_args(self, nca), mul_from_args(self, ncb)],
                anti,
            )?;
            return Ok(Some(self.mul_(vec![self.mul_(c), inner])));
        }
        if crate::order::compare(a, b) == std::cmp::Ordering::Greater {
            let swapped = self.commutator(class, &[b.clone(), a.clone()], anti)?;
            return Ok(Some(if anti {
                swapped
            } else {
                self.mul_(vec![self.integer(-1), swapped])
            }));
        }
        Ok(None)
    }
    fn q_doit(&self, e: &Expr, _deep: bool) -> Result<Expr> {
        self.doit(e)
    }
    fn commutator_expand_pow(&self, e: &Expr, a: &Expr, b: &Expr, sign: i64) -> Result<Expr> {
        use crate::assume::{Fact, ask};
        let (base, exp) = (&a.args()[0], &a.args()[1]);
        let Some(n) = exp
            .as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64())
        else {
            let _ = ask(exp, Fact::Integer);
            return Ok(e.clone());
        };
        if n.abs() <= 1 {
            return Ok(e.clone());
        }
        let (base, n) = if n < 0 {
            (self.pow_(base, &self.integer(-1)), -n)
        } else {
            (base.clone(), n)
        };
        let comm = self.q_role_new(QRole::Commutator, vec![base.clone(), b.clone()])?;
        let comm = self.q_expand_hints(&comm, &["commutator"])?;
        let p = |k: i64| self.pow_(&base, &self.integer(k));
        let mut result = self.mul_(vec![p(n - 1), comm.clone()]);
        for i in 1..n {
            let t = self.mul_(vec![p(n - 1 - i), comm.clone(), p(i)]);
            result = self.add_(vec![result, t]);
        }
        let r = self.mul_(vec![self.integer(sign), self.expand(&result)?]);
        Ok(r)
    }
    fn q_doit_node(&self, n: &Expr, args: Vec<Expr>) -> Result<Expr> {
        let Node::Opaque(class, _) = n.node() else {
            return Ok(n.clone());
        };
        if is(n, QRole::Commutator) || is(n, QRole::AntiCommutator) {
            return self.commutator_doit(n, true);
        }
        if is(n, QRole::Density) {
            // `Density.doit()`: its outer products, the states as given.
            return self.density_doit(n);
        }
        if is(n, QRole::Tr) {
            // `Tr.doit()` doesn't do its arguments.
            return self.tr_doit(n);
        }
        if is(n, QRole::WignerD) {
            // `WignerD.doit()`: `WignerD(*args, evaluate=True)`.
            return self.wigner_d_eval(n);
        }
        if info(n).is_some_and(|i| super::cg::is_coefficient(&i) || super::cg::is_wigner_fn(&i)) {
            // `doit` of a coefficient doesn't do its arguments.
            return self.coefficient_doit(n);
        }
        let rebuilt = self.q_new(class, args)?;
        if is(&rebuilt, QRole::InnerProduct) {
            return self.inner_product_doit(&rebuilt);
        }
        Ok(rebuilt)
    }
}
