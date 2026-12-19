//! The spin eigenstates `JxKet`, `JxBra`, `JyKet`, `JyBra`, `JzKet`,
//! `JzBra` (`SpinState`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Axis, m_values, opt_expr};
use crate::display::to_str;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::opaque::OpaqueClass;
use crate::quantum::registry::{Opts, QArg, QRole, info, opt, set_opt};
use crate::quantum::represent::as_matrix;
use crate::{Compound, Context, Expr, Result, Special};

/// The dual class of a spin state class.
pub(crate) fn spin_dual(r: QRole) -> Option<QRole> {
    Some(match r {
        QRole::JxKet => QRole::JxBra,
        QRole::JxBra => QRole::JxKet,
        QRole::JyKet => QRole::JyBra,
        QRole::JyBra => QRole::JyKet,
        QRole::JzKet => QRole::JzBra,
        QRole::JzBra => QRole::JzKet,
        QRole::JxKetCoupled => QRole::JxBraCoupled,
        QRole::JxBraCoupled => QRole::JxKetCoupled,
        QRole::JyKetCoupled => QRole::JyBraCoupled,
        QRole::JyBraCoupled => QRole::JyKetCoupled,
        QRole::JzKetCoupled => QRole::JzBraCoupled,
        QRole::JzBraCoupled => QRole::JzKetCoupled,
        _ => return None,
    })
}

/// Whether `2*x` is an integer (`2*x == int(2*x)`).
fn twice_integral(c: &Context, x: &Expr) -> bool {
    let t = c.mul_(vec![c.integer(2), x.clone()]);
    match t.as_number() {
        Some(crate::number::Number::Integer(_)) => true,
        Some(n @ crate::number::Number::Float(_)) => n.to_f64().fract() == 0.0,
        _ => false,
    }
}

/// A SymPy integer as a Python index.
fn py_int(e: &Expr) -> Result<i64> {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => i
            .to_i64()
            .ok_or_else(|| Error::Overflow("Python int too large".into())),
        _ => Err(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            crate::quantum::qexpr::class_name(e)
        ))),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumSpinStatesContextInternal {
    /// `SpinState.__new__(cls, j, m)`.
    fn spin_state_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// `SpinState._represent_base(**options)` with the angles given.
    fn spin_state_base(&self, e: &Expr, ang: [Expr; 3], opts: &Opts) -> Result<Expr>;
    /// The Euler angles of `_represent_<basis>Op` of a ket of `axis`.
    fn spin_angles(&self, axis: Axis, basis: Axis, opts: &Opts) -> Result<[Expr; 3]>;
    /// `SpinState._rewrite_basis(basis, evect, **options)`.
    fn spin_rewrite_basis(&self, e: &Expr, axis: Axis, opts: &Opts) -> Result<Expr>;
    /// `SpinState._eval_innerproduct_J?Bra(bra)`.
    fn spin_innerproduct(&self, ket: &Expr, bra: &Expr, axis: Axis) -> Result<Expr>;
    /// The built-in methods of the spin states.
    fn spin_state_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumSpinStatesContextInternal for crate::Context {
    fn spin_state_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let [j, m] = args else {
            return Err(Error::Type(format!(
                "{}.__new__() takes 3 positional arguments but {} were given",
                class.name(),
                args.len() + 1
            )));
        };
        let num = crate::assume::is_number;
        if num(j) {
            if !twice_integral(self, j) {
                return Err(Error::InvalidArgument(format!(
                    "j must be integer or half-integer, got: {}",
                    to_str(j)
                )));
            }
            if self.is_lt(j, &self.zero()) == Some(true) {
                return Err(Error::InvalidArgument(format!(
                    "j must be >= 0, got: {}",
                    to_str(j)
                )));
            }
        }
        if num(m) && !twice_integral(self, m) {
            return Err(Error::InvalidArgument(format!(
                "m must be integer or half-integer, got: {}",
                to_str(m)
            )));
        }
        if num(j) && num(m) {
            let am = self.func(crate::Func::Abs, std::slice::from_ref(m))?;
            if self.is_gt(&am, j) == Some(true) {
                return Err(Error::InvalidArgument(format!(
                    "Allowed values for m are -j <= m <= j, got j, m: {}, {}",
                    to_str(j),
                    to_str(m)
                )));
            }
            let d = self.sub_(j, m);
            let integral = match d.as_number() {
                Some(crate::number::Number::Integer(_)) => true,
                Some(n @ crate::number::Number::Float(_)) => n.to_f64().fract() == 0.0,
                _ => false,
            };
            if !integral {
                return Err(Error::InvalidArgument(format!(
                    "Both j and m must be integer or half-integer, got j, m: {}, {}",
                    to_str(j),
                    to_str(m)
                )));
            }
        }
        self.q_raw(class, vec![j.clone(), m.clone()])
    }
    fn spin_state_base(&self, e: &Expr, ang: [Expr; 3], opts: &Opts) -> Result<Expr> {
        let l = self.q_label(e)?;
        let (j, m) = (&l[0], &l[1]);
        let _ = opts;
        let (size, mvals) = m_values(self, j)?;
        let mut data = Vec::with_capacity(size);
        for mval in &mvals {
            let d = self.wigner_d_new([
                j.clone(),
                mval.clone(),
                m.clone(),
                ang[0].clone(),
                ang[1].clone(),
                ang[2].clone(),
            ])?;
            data.push(if crate::assume::is_number(m) {
                self.wigner_d_eval(&d)?
            } else {
                d
            });
        }
        Ok(self.mat(&Matrix::new(size, 1, data)))
    }
    fn spin_angles(&self, axis: Axis, basis: Axis, opts: &Opts) -> Result<[Expr; 3]> {
        let pi = self.special(Special::Pi);
        let three_halves = self.mul_(vec![pi.clone(), self.rational(3, 2)?]);
        let half = self.div_(&pi, &self.integer(2));
        let get = |k: &str| opt_expr(opts, k, self.zero());
        let (a, b, g) = (get("alpha"), get("beta"), get("gamma"));
        Ok(match (axis, basis) {
            (Axis::X, Axis::X) | (Axis::Y, Axis::Y) | (Axis::Z, Axis::Z) => [a, b, g],
            (Axis::X, Axis::Y) => [three_halves, b, g],
            (Axis::X, Axis::Z) => [a, half, g],
            (Axis::Y, Axis::X) => [a, b, half],
            (Axis::Y, Axis::Z) => [three_halves, self.neg_(&half), half],
            (Axis::Z, Axis::X) => [a, three_halves, g],
            (Axis::Z, Axis::Y) => [three_halves, half.clone(), half],
        })
    }
    fn spin_rewrite_basis(&self, e: &Expr, axis: Axis, opts: &Opts) -> Result<Expr> {
        let i = info(e).unwrap();
        let bra = i.is(QRole::Bra);
        let coupled = i.is(QRole::CoupledSpinState);
        let evect = match (coupled, bra) {
            (false, false) => axis.ket(),
            (false, true) => axis.bra(),
            (true, false) => axis.ket_coupled(),
            (true, true) => axis.bra_coupled(),
        };
        let l = self.q_label(e)?;
        let j = l[0].clone();
        let extra = e.args()[2..].to_vec();
        let basis = self.q_role_new(axis.op(), vec![self.symbol("J")])?;
        let mut ropts = opts.clone();
        set_opt(&mut ropts, "basis", QArg::Expr(basis.clone()));
        if crate::assume::is_number(&j) {
            let start = if coupled {
                py_int(&self.coupled_start(&j)?)?
            } else {
                0
            };
            let vect = self.represent(e, &ropts)?;
            let v = as_matrix(&vect).ok_or_else(|| Error::Type("expected a vector".into()))?;
            let n = py_int(&self.add_(vec![
                self.mul_(vec![self.integer(2), j.clone()]),
                self.one(),
            ]))?;
            let mut terms = vec![];
            for k in 0..n {
                let mut a = vec![j.clone(), self.sub_(&j, &self.integer(k))];
                a.extend(extra.iter().cloned());
                let st = self.q_role_new(evect, a)?;
                let idx = (start + k) as usize;
                let x = v
                    .data
                    .get(idx)
                    .cloned()
                    .ok_or_else(|| Error::Index("index out of range".into()))?;
                terms.push(self.mul_(vec![x, st]));
            }
            let result = self.add_(terms);
            if coupled && matches!(opt(opts, "coupled"), Some(QArg::Bool(false))) {
                return self.spin_uncouple(&result, &QArg::None, &QArg::None);
            }
            return Ok(result);
        }
        let mut mi = self.symbol("mi");
        if self.subs(e, &mi, &self.zero())? != *e {
            mi = self.symbol("mi1");
        }
        let test_args = if coupled {
            vec![
                self.zero(),
                mi.clone(),
                self.tuple(&[self.zero(), self.zero()])?,
            ]
        } else {
            vec![self.zero(), mi.clone()]
        };
        let test = self.q_new(&i.class, test_args)?;
        let mut topts = Opts::new();
        set_opt(&mut topts, "basis", QArg::Expr(basis));
        let rep = self.represent(&test, &topts)?;
        let v = as_matrix(&rep).ok_or_else(|| Error::Type("expected a vector".into()))?;
        let first = v.data[0].clone();
        let d = if bra { first.args()[0].clone() } else { first };
        let angles = d.args()[3..6].to_vec();
        if angles.iter().all(Expr::is_zero) {
            return Ok(e.clone());
        }
        let mut a = vec![j.clone(), mi.clone()];
        a.extend(extra);
        let state = self.q_role_new(evect, a)?;
        let lt = self.wigner_d_new([
            j.clone(),
            mi.clone(),
            l[1].clone(),
            angles[0].clone(),
            angles[1].clone(),
            angles[2].clone(),
        ])?;
        let lim = self.tuple(&[mi, self.neg_(&j), j])?;
        self.limits_new(Compound::Sum, &self.mul_(vec![lt, state]), &[lim], 1)
    }
    fn spin_innerproduct(&self, ket: &Expr, bra: &Expr, axis: Axis) -> Result<Expr> {
        let kl = self.q_label(ket)?;
        let bl = self.q_label(bra)?;
        let kd =
            |a: &Expr, b: &Expr| self.func(crate::Func::KroneckerDelta, &[a.clone(), b.clone()]);
        let mut result = kd(&kl[0], &bl[0])?;
        let bi = info(bra).unwrap();
        let ki = info(ket).unwrap();
        if self.q_dual_class(&bi)? != ki.class {
            let name = format!("_represent_{}Op", super::ops::axis_name(axis));
            let rep = match self.q_method(ket, &name, &[QArg::None], &Opts::new()) {
                Some(r) => match r? {
                    QArg::Expr(x) => x,
                    _ => return Err(Error::Type("expected a matrix".into())),
                },
                None => return Err(Error::Attribute(name)),
            };
            let v = as_matrix(&rep).ok_or_else(|| Error::Type("expected a vector".into()))?;
            let idx = py_int(&self.sub_(&bl[0], &bl[1]))?;
            let len = v.data.len() as i64;
            let pos = if idx < 0 { idx + len } else { idx };
            let x = v
                .data
                .get(pos as usize)
                .cloned()
                .filter(|_| pos >= 0)
                .ok_or_else(|| Error::Index("index out of range".into()))?;
            result = self.mul_(vec![result, x]);
        } else {
            result = self.mul_(vec![
                result,
                self.mul_(vec![kd(&kl[0], &bl[0])?, kd(&kl[1], &bl[1])?]),
            ]);
        }
        Ok(result)
    }
    fn spin_state_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        match (role, name) {
            (QRole::SpinState, _) if name.starts_with("_eval_rewrite_as_") => {
                let axis = Axis::from_name(&name["_eval_rewrite_as_".len()..])?;
                ex(self.spin_rewrite_basis(e, axis, opts))
            }
            (QRole::SpinState, _) if name.starts_with("_eval_innerproduct_") => {
                let target = &name["_eval_innerproduct_".len()..];
                let axis = match target {
                    "JxBra" => Axis::X,
                    "JyBra" => Axis::Y,
                    "JzBra" => Axis::Z,
                    _ => return None,
                };
                let bra = args.first()?.expr()?.clone();
                ex(self.spin_innerproduct(e, &bra, axis))
            }
            (QRole::CoupledSpinState, "_represent_coupled_base") => {
                let get = |k: &str| opt_expr(opts, k, self.zero());
                ex(self.coupled_represent_base(e, [get("alpha"), get("beta"), get("gamma")], opts))
            }
            (QRole::JxKetCoupled | QRole::JyKetCoupled | QRole::JzKetCoupled, _) => {
                let axis = super::coupled::axis_of(role)?;
                if name == "_represent_default_basis" {
                    return self.q_method(e, "_represent_JzOp", &[QArg::None], opts);
                }
                let basis = name
                    .strip_prefix("_represent_")
                    .and_then(|s| s.strip_suffix("Op"))
                    .and_then(Axis::from_name)?;
                ex((|| {
                    let ang = self.spin_angles(axis, basis, opts)?;
                    self.coupled_represent_base(e, ang, opts)
                })())
            }
            (QRole::JxKet | QRole::JyKet | QRole::JzKet, _) => {
                let axis = match role {
                    QRole::JxKet => Axis::X,
                    QRole::JyKet => Axis::Y,
                    _ => Axis::Z,
                };
                if name == "_represent_default_basis" {
                    let n = format!("_represent_{}Op", super::ops::axis_name(axis));
                    return self.q_method(e, &n, &[QArg::None], opts);
                }
                let basis = name
                    .strip_prefix("_represent_")
                    .and_then(|s| s.strip_suffix("Op"))
                    .and_then(Axis::from_name)?;
                ex((|| {
                    let ang = self.spin_angles(axis, basis, opts)?;
                    self.spin_state_base(e, ang, opts)
                })())
            }
            _ => None,
        }
    }
}
