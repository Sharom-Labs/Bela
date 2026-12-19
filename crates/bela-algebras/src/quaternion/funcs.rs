//! `exp`, `log`, `pow_cos_sin`, `angle`, `mensor`, the parts (`vector_part`,
//! `axis`, `index_vector`) and the tests (`is_pure`, `is_zero_quaternion`,
//! `arc_coplanar`, `vector_coplanar`, `parallel`, `orthogonal`).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{Operand, Quaternion, value_error};
use crate::Result;
use crate::assume::{Fact, ask, fuzzy_not, fuzzy_or};
use crate::expr::{Expr, Func};
use crate::matrix_data::DetMethod;
use crate::matrix_data::Matrix;
use crate::matrix_data::MatrixError;

#[cfg(test)]
mod adopted_zero_vector_tests {
    use super::*;
    use crate::expr::{Context, Special};

    #[test]
    fn exp_nilpotent_vector_uses_exact_finite_power_series() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let i = c.special(Special::ImaginaryUnit);
        let q = c
            .quaternion([c.zero(), c.one(), i.clone(), c.zero()], false, None)
            .unwrap();
        assert_eq!(
            c.quat_mul(&q, &q).unwrap().args(),
            [c.zero(), c.zero(), c.zero(), c.zero()]
        );
        let result = c.quaternion_exp(&q).unwrap();
        assert_eq!(result.args(), [c.one(), c.one(), i, c.zero()]);
        assert!(!result.real_field);
    }

    #[test]
    fn positive_scalar_log_and_noninvertible_error_are_not_false_zero_logs() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let q = c.quat(c.one(), c.zero(), c.zero(), c.zero()).unwrap();
        assert_eq!(
            c.quaternion_log(&q).unwrap().args(),
            [c.zero(), c.zero(), c.zero(), c.zero()]
        );
        let q = c.quat(c.zero(), c.zero(), c.zero(), c.zero()).unwrap();
        assert!(matches!(
            c.quaternion_log(&q),
            Err(crate::Error::InvalidArgument(_))
        ));
        let q = c.quat(c.int(-1), c.zero(), c.zero(), c.zero()).unwrap();
        assert_ne!(
            c.quaternion_log(&q).unwrap().args(),
            [c.zero(), c.zero(), c.zero(), c.zero()]
        );
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuaternionFuncsContext {
    /// `q.exp()`: `e**a*(cos||v|| + v/||v||*sin||v||)`.
    fn quaternion_exp(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.log()`: `log||q|| + v/||v||*acos(a/||q||)`.
    fn quaternion_log(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.pow_cos_sin(p)`: `||q||**p * (cos(p*a) + u*sin(p*a))`.
    fn quaternion_pow_cos_sin(&self, q: &Quaternion, p: &Expr) -> Result<Quaternion>;
    /// `q.vector_part()`.
    fn quaternion_vector_part(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.axis()`: the normalized vector part.
    fn quaternion_axis(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.index_vector()`: `q.norm() * q.axis()`.
    fn quaternion_index_vector(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.angle()`: `2*atan2(||v||, a)`.
    fn quaternion_angle(&self, q: &Quaternion) -> Result<Expr>;
    /// `q.mensor()`: `log(q.norm())`.
    fn quaternion_mensor(&self, q: &Quaternion) -> Result<Expr>;
    /// `q.is_pure()`.
    fn quaternion_is_pure(&self, q: &Quaternion) -> Option<bool>;
    /// `q.is_zero_quaternion()`.
    fn quaternion_is_zero(&self, q: &Quaternion) -> Result<Option<bool>>;
    /// `q1.arc_coplanar(q2)`.
    fn quaternion_arc_coplanar(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Option<bool>>;
    /// `Quaternion.vector_coplanar(q1, q2, q3)`.
    fn quaternion_vector_coplanar(
        &self,
        q1: &Quaternion,
        q2: &Quaternion,
        q3: &Quaternion,
    ) -> Result<Option<bool>>;
    /// `q1.parallel(q2)`: whether `q1*q2 - q2*q1` is zero.
    fn quaternion_parallel(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Option<bool>>;
    /// `q1.orthogonal(q2)`: whether `q1*q2 + q2*q1` is zero.
    fn quaternion_orthogonal(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Option<bool>>;
}

impl QuaternionFuncsContext for crate::Context {
    fn quaternion_exp(&self, q: &Quaternion) -> Result<Quaternion> {
        let vn = self.vector_norm(q);
        let ea = self.q_f(Func::Exp, std::slice::from_ref(&q.a));
        let a = self.q_mul(&ea, &self.q_f(Func::Cos, std::slice::from_ref(&vn)));
        // #30141: sin(vn)/vn has a removable singularity, including for
        // nonzero nilpotent complex vector parts. Preserve real_field.
        let scale = if ask(&vn, Fact::Zero) == Some(true) {
            a.clone()
        } else {
            self.q_mul(&ea, &self.q_f(Func::Sinc, std::slice::from_ref(&vn)))
        };
        let part = |x: &Expr| self.q_mul(&scale, x);
        self.quaternion([a, part(&q.b), part(&q.c), part(&q.d)], q.real_field, None)
    }
    fn quaternion_log(&self, q: &Quaternion) -> Result<Quaternion> {
        let vn = self.vector_norm(q);
        let qn = self.quaternion_norm(q)?;
        if ask(&qn, Fact::Zero) == Some(true) {
            return Err(value_error(
                "Cannot compute logarithm for a zero quaternion",
            ));
        }
        let a = self.q_f(Func::Log, std::slice::from_ref(&qn));
        // Adopt #28565 for positive real scalar quaternions only. Master's
        // vn==0 test also erases nonzero nilpotent vector parts and loses
        // the branch of a negative scalar: neither is a logarithm.
        if ask(&q.a, Fact::Positive) == Some(true)
            && [&q.b, &q.c, &q.d]
                .into_iter()
                .all(|x| ask(x, Fact::Zero) == Some(true))
        {
            return self.quat(a, self.zero(), self.zero(), self.zero());
        }
        let ac = self.q_f(Func::Acos, &[self.q_div(&q.a, &qn)]);
        let part = |x: &Expr| self.q_div(&self.q_mul(x, &ac), &vn);
        self.quat(a, part(&q.b), part(&q.c), part(&q.d))
    }
    fn quaternion_pow_cos_sin(&self, q: &Quaternion, p: &Expr) -> Result<Quaternion> {
        let (v, angle) = self.quaternion_to_axis_angle(q)?;
        let q2 = self.quaternion_from_axis_angle(&v, &self.q_mul(p, &angle))?;
        let n = self.quaternion_norm(q)?;
        self.quat_scale(&q2, self.pow_(&n, p))
    }
    fn quaternion_vector_part(&self, q: &Quaternion) -> Result<Quaternion> {
        self.quat(self.zero(), q.b.clone(), q.c.clone(), q.d.clone())
    }
    fn quaternion_axis(&self, q: &Quaternion) -> Result<Quaternion> {
        let axis = self.quaternion_normalize(&self.quaternion_vector_part(q)?)?;
        self.quat(self.zero(), axis.b, axis.c, axis.d)
    }
    fn quaternion_index_vector(&self, q: &Quaternion) -> Result<Quaternion> {
        let n = self.quaternion_norm(q)?;
        let axis = self.quaternion_axis(q)?;
        self.quat_rscale(n, &axis)
    }
    fn quaternion_angle(&self, q: &Quaternion) -> Result<Expr> {
        let vn = self.quaternion_norm(&self.quaternion_vector_part(q)?)?;
        let t = self.q_f(Func::Atan2, &[vn, q.a.clone()]);
        Ok(self.q_imul(2, &t))
    }
    fn quaternion_mensor(&self, q: &Quaternion) -> Result<Expr> {
        let n = self.quaternion_norm(q)?;
        Ok(self.q_f(Func::Log, &[n]))
    }
    fn quaternion_is_pure(&self, q: &Quaternion) -> Option<bool> {
        ask(&q.a, Fact::Zero)
    }
    fn quaternion_is_zero(&self, q: &Quaternion) -> Result<Option<bool>> {
        Ok(ask(&self.quaternion_norm(q)?, Fact::Zero))
    }
    fn quaternion_arc_coplanar(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Option<bool>> {
        if self.quaternion_is_zero(q1)? == Some(true) || self.quaternion_is_zero(q2)? == Some(true)
        {
            return Err(value_error("Neither of the given quaternions can be 0"));
        }
        let (a1, a2) = (self.quaternion_axis(q1)?, self.quaternion_axis(q2)?);
        let other = Operand::Quat(a2);
        let diff = self.quaternion_sub(&a1, &other)?;
        let first = self.quaternion_is_zero(&diff)?;
        let sum = self.quaternion_add(&a1, &other)?;
        Ok(fuzzy_or([first, self.quaternion_is_zero(&sum)?]))
    }
    fn quaternion_vector_coplanar(
        &self,
        q1: &Quaternion,
        q2: &Quaternion,
        q3: &Quaternion,
    ) -> Result<Option<bool>> {
        for q in [q1, q2, q3] {
            if fuzzy_not(self.quaternion_is_pure(q)) == Some(true) {
                return Err(value_error("The given quaternions must be pure"));
            }
        }
        let mut data = Vec::with_capacity(9);
        for q in [q1, q2, q3] {
            data.extend([q.b.clone(), q.c.clone(), q.d.clone()]);
        }
        let m = Matrix::new(3, 3, data);
        let det = self
            .matrix_det(&m, DetMethod::Bareiss)
            .map_err(|e| match e {
                MatrixError::Core(e) => e,
                e => crate::error::Error::Unsupported(e.to_string()),
            })?;
        Ok(ask(&det, Fact::Zero))
    }
    fn quaternion_parallel(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Option<bool>> {
        self.pure_pair(q1, q2, "The provided quaternions must be pure")?;
        let p = self.quat_mul(q1, q2)?;
        let r = self.quat_mul(q2, q1)?;
        self.quaternion_is_zero(&self.quaternion_sub(&p, &Operand::Quat(r))?)
    }
    fn quaternion_orthogonal(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Option<bool>> {
        self.pure_pair(q1, q2, "The given quaternions must be pure")?;
        let p = self.quat_mul(q1, q2)?;
        let r = self.quat_mul(q2, q1)?;
        self.quaternion_is_zero(&self.quaternion_add(&p, &Operand::Quat(r))?)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuaternionFuncsContextInternal {
    /// `sqrt(q.b**2 + q.c**2 + q.d**2)`.
    fn vector_norm(&self, q: &Quaternion) -> Expr;
    fn pure_pair(&self, q1: &Quaternion, q2: &Quaternion, msg: &str) -> Result<()>;
}

impl QuaternionFuncsContextInternal for crate::Context {
    fn vector_norm(&self, q: &Quaternion) -> Expr {
        let s = self.q_add(&self.q_pow(&q.b, 2), &self.q_pow(&q.c, 2));
        self.q_sqrt(&self.q_add(&s, &self.q_pow(&q.d, 2)))
    }
    fn pure_pair(&self, q1: &Quaternion, q2: &Quaternion, msg: &str) -> Result<()> {
        if fuzzy_not(self.quaternion_is_pure(q1)) == Some(true)
            || fuzzy_not(self.quaternion_is_pure(q2)) == Some(true)
        {
            return Err(value_error(msg));
        }
        Ok(())
    }
}
