//! Pauli operators and states (`pauli.py`): `SigmaX`, `SigmaY`, `SigmaZ`,
//! `SigmaMinus`, `SigmaPlus`, the two-level states `SigmaZKet` and
//! `SigmaZBra`, and `qsimplify_pauli`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{Opts, QArg, QRole, info, is};
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::order::args_cnc;
use crate::{Expr, Func, Node, Result, Special};

/// The Pauli operator classes, most derived first.
const SIGMAS: [QRole; 5] = [
    QRole::SigmaX,
    QRole::SigmaY,
    QRole::SigmaZ,
    QRole::SigmaMinus,
    QRole::SigmaPlus,
];

/// The Pauli class of an operator (its nearest one).
pub(crate) fn sigma_role(e: &Expr) -> Option<QRole> {
    let i = info(e)?;
    i.roles.iter().copied().find(|r| SIGMAS.contains(r))
}

/// `(str, LaTeX subscript)` of a Pauli class.
pub(crate) fn sigma_names(r: QRole) -> (&'static str, &'static str) {
    match r {
        QRole::SigmaX => ("SigmaX", "x"),
        QRole::SigmaY => ("SigmaY", "y"),
        QRole::SigmaZ => ("SigmaZ", "z"),
        QRole::SigmaMinus => ("SigmaMinus", "-"),
        _ => ("SigmaPlus", "+"),
    }
}

/// `op.use_name`: `bool(op.name)`.
pub(crate) fn use_name(e: &Expr) -> bool {
    let Some(n) = e.args().first() else {
        return false;
    };
    match n.node() {
        Node::Special(Special::False) => false,
        Node::Number(x) => !x.is_zero(),
        _ => true,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumPauliContext {
    /// `_qsimplify_pauli_product(a, b)`; `None` where SymPy's falls
    /// through.
    fn qsimplify_pauli_product(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `qsimplify_pauli(e)`.
    fn qsimplify_pauli(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumPauliContext for crate::Context {
    fn qsimplify_pauli_product(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let (Some(ra), Some(rb)) = (
            sigma_role(a).filter(|_| is(a, QRole::SigmaOpBase)),
            sigma_role(b).filter(|_| is(b, QRole::SigmaOpBase)),
        ) else {
            return Ok(Some(self.mul_(vec![a.clone(), b.clone()])));
        };
        let (na, nb) = (Self::name_of(a), Self::name_of(b));
        if na != nb {
            let lt = self
                .is_lt(&na, &nb)
                .ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()))?;
            return Ok(Some(if lt {
                self.mul_(vec![a.clone(), b.clone()])
            } else {
                self.mul_(vec![b.clone(), a.clone()])
            }));
        }
        let i = || self.imaginary_unit();
        let ni = || self.mul_(vec![self.integer(-1), self.imaginary_unit()]);
        let s = |r: QRole| self.sigma(r, &na);
        use QRole::{SigmaMinus as M, SigmaPlus as P, SigmaX as X, SigmaY as Y, SigmaZ as Z};
        let r = match (ra, rb) {
            (X, X) | (Y, Y) | (Z, Z) => self.one(),
            (X, Y) => self.mul_(vec![i(), s(Z)?]),
            (X, Z) => self.mul_(vec![ni(), s(Y)?]),
            (X, M) => self.half_plus_sz(1, &na)?,
            (X, P) => self.half_plus_sz(-1, &na)?,
            (Y, X) => self.mul_(vec![ni(), s(Z)?]),
            (Y, Z) => self.mul_(vec![i(), s(X)?]),
            (Y, M) => self.half_sz(Some(ni()), 1, &na)?,
            (Y, P) => self.half_sz(Some(i()), -1, &na)?,
            (Z, X) => self.mul_(vec![i(), s(Y)?]),
            (Z, Y) => self.mul_(vec![ni(), s(X)?]),
            (Z, M) => self.mul_(vec![self.integer(-1), s(M)?]),
            (Z, P) => s(P)?,
            (M, X) => self.half_sz(None, -1, &na)?,
            (M, Y) => self.half_sz(Some(ni()), -1, &na)?,
            (M, Z) => self.sigma(M, &nb)?,
            (M, M) | (P, P) => self.zero(),
            (M, P) => self.half_plus_sz(-1, &na)?,
            (P, X) => self.half_sz(None, 1, &na)?,
            (P, Y) => self.half_sz(Some(i()), 1, &na)?,
            (P, Z) => self.mul_(vec![self.integer(-1), s(P)?]),
            (P, M) => self.half_sz(None, 1, &na)?,
            _ => return Ok(None),
        };
        Ok(Some(r))
    }
    fn qsimplify_pauli(&self, e: &Expr) -> Result<Expr> {
        if is(e, QRole::Operator) {
            return Ok(e.clone());
        }
        match e.node() {
            Node::Add(_) | Node::Pow(_) | Node::Func(Func::Exp, _) => {
                let args = crate::order::sympy_args(e)
                    .iter()
                    .map(|a| self.qsimplify_pauli(a))
                    .collect::<Result<Vec<_>>>()?;
                self.rebuild(e.node(), args)
            }
            Node::Mul(_) => {
                let (mut c, nc) = args_cnc(e);
                let mut nc: std::collections::VecDeque<Expr> = nc.into();
                let mut nc_s = vec![];
                let pauli = |x: &Expr| is(x, QRole::SigmaOpBase);
                while let Some(mut curr) = nc.pop_front() {
                    while let Some(next) = nc.front()
                        && pauli(&curr)
                        && pauli(next)
                        && Self::name_of(&curr) == Self::name_of(next)
                    {
                        let x = nc.pop_front().unwrap();
                        let y = self.qsimplify_pauli_product(&curr, &x)?.ok_or_else(|| {
                            Error::Attribute("'NoneType' object has no attribute 'args_cnc'".into())
                        })?;
                        let (c1, nc1) = args_cnc(&y);
                        curr = self.mul_(nc1);
                        c.extend(c1);
                    }
                    nc_s.push(curr);
                }
                Ok(self.mul_(vec![self.mul_(c), self.mul_(nc_s)]))
            }
            _ => Ok(e.clone()),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumPauliContextInternal {
    fn sigma(&self, r: QRole, name: &Expr) -> Result<Expr>;
    fn name_of(e: &Expr) -> Expr;
    /// `(1 + sign*SigmaZ(name))/2` (`sign` +1 or -1), times `coef`.
    fn half_sz(&self, coef: Option<Expr>, sign: i64, name: &Expr) -> Result<Expr>;
    /// `S.Half + sign*SigmaZ(name)/2`.
    fn half_plus_sz(&self, sign: i64, name: &Expr) -> Result<Expr>;
    /// `SigmaX(...)` and friends' `_eval_adjoint`.
    fn sigma_adjoint(&self, e: &Expr) -> Option<Result<Expr>>;
    /// The Pauli operators' `_eval_power(e)`, `None` for a plain power.
    fn sigma_power(&self, e: &Expr, exp: &Expr) -> Option<Expr>;
    /// `SigmaZKet(n)` / `SigmaZBra(n)`.
    fn sigma_z_state_new(&self, class: &crate::opaque::OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// The built-in methods of the Pauli classes.
    fn pauli_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    fn pauli_format(&self, m: Matrix, opts: &Opts) -> Result<Expr>;
    fn sigma_z_ket_native(
        &self,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumPauliContextInternal for crate::Context {
    fn sigma(&self, r: QRole, name: &Expr) -> Result<Expr> {
        self.q_role_new(r, vec![name.clone()])
    }
    fn name_of(e: &Expr) -> Expr {
        e.args().first().cloned().unwrap_or_else(|| e.clone())
    }
    fn half_sz(&self, coef: Option<Expr>, sign: i64, name: &Expr) -> Result<Expr> {
        let sz = self.sigma(QRole::SigmaZ, name)?;
        let s = self.add_(vec![self.one(), self.mul_(vec![self.integer(sign), sz])]);
        let body = match coef {
            Some(c) => self.mul_(vec![c, s]),
            None => s,
        };
        Ok(self.div_(&body, &self.integer(2)))
    }
    fn half_plus_sz(&self, sign: i64, name: &Expr) -> Result<Expr> {
        let sz = self.sigma(QRole::SigmaZ, name)?;
        let t = self.div_(&self.mul_(vec![self.integer(sign), sz]), &self.integer(2));
        Ok(self.add_(vec![self.rational(1, 2)?, t]))
    }
    fn sigma_adjoint(&self, e: &Expr) -> Option<Result<Expr>> {
        let r = sigma_role(e)?;
        let name = Self::name_of(e);
        Some(match r {
            QRole::SigmaMinus => self.sigma(QRole::SigmaPlus, &name),
            QRole::SigmaPlus => self.sigma(QRole::SigmaMinus, &name),
            _ => Ok(e.clone()),
        })
    }
    fn sigma_power(&self, e: &Expr, exp: &Expr) -> Option<Expr> {
        let r = sigma_role(e)?;
        let n = super::qubit::int_of(exp)?;
        if n <= 0 {
            return None;
        }
        match r {
            QRole::SigmaMinus | QRole::SigmaPlus => Some(self.zero()),
            _ => {
                let odd = n % 2 == 1;
                let base = self.sigma(r, &Self::name_of(e)).ok()?;
                Some(self.pow_(&base, &self.integer(i64::from(odd))))
            }
        }
    }
    fn sigma_z_state_new(&self, class: &crate::opaque::OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let [n] = args else {
            return Err(Error::Type(format!(
                "__new__() takes 2 positional arguments but {} were given",
                args.len() + 1
            )));
        };
        if !n.as_number().is_some_and(|x| x.is_zero() || x.is_one()) {
            return Err(Error::InvalidArgument("n must be 0 or 1".into()));
        }
        self.q_raw(class, vec![n.clone()])
    }
    fn pauli_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let _ = opts;
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let other = || args.first().and_then(QArg::expr).cloned();
        let me = Self::name_of(e);
        let same = |o: &Expr| Self::name_of(o) == me;
        let s = |r: QRole| self.sigma(r, &me);
        let two_i = || self.mul_(vec![self.integer(2), self.imaginary_unit()]);
        let m2i = || self.mul_(vec![self.integer(-2), self.imaginary_unit()]);
        let ints = |v: &[i64]| Matrix::new(2, 2, v.iter().map(|x| self.integer(*x)).collect());
        let named = |o: Expr, f: &dyn Fn() -> Result<Expr>| -> Option<Result<QArg>> {
            if !same(&o) {
                return ex(Ok(self.zero()));
            }
            ex(f())
        };
        use QRole::{SigmaMinus as M, SigmaPlus as P, SigmaX as X, SigmaY as Y, SigmaZ as Z};
        match (role, name) {
            (QRole::SigmaOpBase, "_eval_commutator_BosonOp")
            | (X, "_eval_commutator_BosonOp")
            | (X, "_eval_anticommutator_SigmaY" | "_eval_anticommutator_SigmaZ")
            | (Y, "_eval_anticommutator_SigmaX" | "_eval_anticommutator_SigmaZ")
            | (Z, "_eval_anticommutator_SigmaX" | "_eval_anticommutator_SigmaY")
            | (M | P, "_eval_anticommutator_SigmaZ") => ex(Ok(self.zero())),
            (X, "_eval_commutator_SigmaY") => {
                named(other()?, &|| Ok(self.mul_(vec![two_i(), s(Z)?])))
            }
            (X, "_eval_commutator_SigmaZ") => {
                named(other()?, &|| Ok(self.mul_(vec![m2i(), s(Y)?])))
            }
            (Y, "_eval_commutator_SigmaZ") => {
                named(other()?, &|| Ok(self.mul_(vec![two_i(), s(X)?])))
            }
            (Y, "_eval_commutator_SigmaX") => {
                named(other()?, &|| Ok(self.mul_(vec![m2i(), s(Z)?])))
            }
            (Z, "_eval_commutator_SigmaX") => {
                named(other()?, &|| Ok(self.mul_(vec![two_i(), s(Y)?])))
            }
            (Z, "_eval_commutator_SigmaY") => {
                named(other()?, &|| Ok(self.mul_(vec![m2i(), s(X)?])))
            }
            (M, "_eval_commutator_SigmaX") => {
                named(other()?, &|| Ok(self.mul_(vec![self.integer(-1), s(Z)?])))
            }
            (M | P, "_eval_commutator_SigmaY") => named(other()?, &|| {
                Ok(self.mul_(vec![self.imaginary_unit(), s(Z)?]))
            }),
            (M, "_eval_commutator_SigmaZ") => ex(Ok(self.mul_(vec![self.integer(2), e.clone()]))),
            (M | P, "_eval_commutator_SigmaMinus") => ex(s(Z)),
            (M | P, "_eval_anticommutator_SigmaX") | (M, "_eval_anticommutator_SigmaPlus") => {
                ex(Ok(self.one()))
            }
            (M, "_eval_anticommutator_SigmaY") => {
                ex(Ok(self.mul_(vec![self.imaginary_unit(), self.integer(-1)])))
            }
            (P, "_eval_commutator_SigmaX") => named(other()?, &|| s(Z)),
            (P, "_eval_commutator_SigmaZ") => named(other()?, &|| {
                Ok(self.mul_(vec![self.integer(-2), e.clone()]))
            }),
            (P, "_eval_anticommutator_SigmaY") => ex(Ok(self.imaginary_unit())),
            (P, "_eval_anticommutator_SigmaMinus") => ex(Ok(self.one())),
            (X | Y | Z | M | P, "_represent_default_basis") => {
                let m = match role {
                    X => ints(&[0, 1, 1, 0]),
                    Y => Matrix::new(
                        2,
                        2,
                        vec![
                            self.zero(),
                            self.mul_(vec![self.integer(-1), self.imaginary_unit()]),
                            self.imaginary_unit(),
                            self.zero(),
                        ],
                    ),
                    Z => ints(&[1, 0, 0, -1]),
                    M => ints(&[0, 0, 1, 0]),
                    _ => ints(&[0, 1, 0, 0]),
                };
                ex(self.pauli_format(m, opts))
            }
            (QRole::SigmaZKet, _) => self.sigma_z_ket_native(e, name, args, opts),
            _ => None,
        }
    }
    fn pauli_format(&self, m: Matrix, opts: &Opts) -> Result<Expr> {
        match super::registry::opt(opts, "format") {
            Some(QArg::Str(f)) if f != "sympy" => Err(Error::NotImplemented(format!(
                "Representation in format {f} not implemented."
            ))),
            _ => Ok(self.mat(&m)),
        }
    }
    fn sigma_z_ket_native(
        &self,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let n0 = e.args().first()?.is_zero();
        let ket = |k: i64| self.q_role_new(QRole::SigmaZKet, vec![self.integer(k)]);
        match name {
            "_eval_innerproduct_SigmaZBra" => {
                let bra = args.first()?.expr()?.clone();
                ex(self.func(
                    Func::KroneckerDelta,
                    &[e.args()[0].clone(), bra.args().first()?.clone()],
                ))
            }
            "_apply_from_right_to_SigmaZ" => ex(Ok(if n0 {
                e.clone()
            } else {
                self.mul_(vec![self.integer(-1), e.clone()])
            })),
            "_apply_from_right_to_SigmaX" => ex(ket(if n0 { 1 } else { 0 })),
            "_apply_from_right_to_SigmaY" => ex((|| {
                Ok(if n0 {
                    self.mul_(vec![self.imaginary_unit(), ket(1)?])
                } else {
                    self.mul_(vec![self.integer(-1), self.imaginary_unit(), ket(0)?])
                })
            })()),
            "_apply_from_right_to_SigmaMinus" => ex(if n0 { ket(1) } else { Ok(self.zero()) }),
            "_apply_from_right_to_SigmaPlus" => ex(if n0 { Ok(self.zero()) } else { ket(0) }),
            "_represent_default_basis" => {
                let v = if n0 { [1, 0] } else { [0, 1] };
                let m = Matrix::new(2, 1, v.iter().map(|x| self.integer(*x)).collect());
                ex(self.pauli_format(m, opts))
            }
            _ => None,
        }
    }
}
