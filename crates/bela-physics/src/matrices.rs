//! Pauli/Dirac matrices and the parallel-axis theorem.
//! SymPy Development Team, BSD-3-Clause; physics/matrices.py.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_core::matrix_node as immutable;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MatricesContext {
    fn physics_pauli(&self, index: i64) -> Result<Expr>;
    fn physics_dirac(&self, index: i64, lower: bool) -> Result<Expr>;
    fn physics_parallel_axis(&self, m: &Expr, x: &Expr, y: &Expr, z: &Expr) -> Result<Expr>;
}

impl MatricesContext for crate::Context {
    fn physics_pauli(&self, index: i64) -> Result<Expr> {
        let i = self.imaginary_unit();
        let values = match index {
            1 => vec![self.zero(), self.one(), self.one(), self.zero()],
            2 => vec![self.zero(), self.neg_(&i), i, self.zero()],
            3 => vec![self.one(), self.zero(), self.zero(), self.int(-1)],
            _ => return Err(Error::Index("Invalid Pauli index".into())),
        };
        immutable::new(self, 2, 2, values)
    }
    fn physics_dirac(&self, index: i64, lower: bool) -> Result<Expr> {
        let i = self.imaginary_unit();
        let mut values = vec![self.zero(); 16];
        let entries: Vec<(usize, Expr)> = match index {
            0 => vec![
                (0, self.one()),
                (5, self.one()),
                (10, self.int(-1)),
                (15, self.int(-1)),
            ],
            1 => vec![
                (3, self.one()),
                (6, self.one()),
                (9, self.int(-1)),
                (12, self.int(-1)),
            ],
            2 => vec![
                (3, self.neg_(&i)),
                (6, i.clone()),
                (9, i.clone()),
                (12, self.neg_(&i)),
            ],
            3 => vec![
                (2, self.one()),
                (7, self.int(-1)),
                (8, self.int(-1)),
                (13, self.one()),
            ],
            5 => vec![
                (2, self.one()),
                (7, self.one()),
                (8, self.one()),
                (13, self.one()),
            ],
            _ => return Err(Error::Index("Invalid Dirac index".into())),
        };
        for (k, v) in entries {
            values[k] = if lower && index != 0 {
                self.neg_(&v)
            } else {
                v
            };
        }
        immutable::new(self, 4, 4, values)
    }
    fn physics_parallel_axis(&self, m: &Expr, x: &Expr, y: &Expr, z: &Expr) -> Result<Expr> {
        self.check_all([m, x, y, z])?;
        let xy = self.mul([self.neg(x)?, y.clone()])?;
        let yz = self.mul([self.neg(y)?, z.clone()])?;
        let zx = self.mul([self.neg(z)?, x.clone()])?;
        let xx = self.pow(x, &self.int(2))?;
        let yy = self.pow(y, &self.int(2))?;
        let zz = self.pow(z, &self.int(2))?;
        let values = vec![
            self.add([yy.clone(), zz.clone()])?,
            xy.clone(),
            zx.clone(),
            xy,
            self.add([xx.clone(), zz])?,
            yz.clone(),
            zx,
            yz,
            self.add([yy, xx])?,
        ];
        let matrix = immutable::new(self, 3, 3, values)?;
        bela_matrices::expressions::ops::binary(
            bela_matrices::expressions::ops::Op::Mul,
            m,
            &matrix,
        )?
        .ok_or_else(|| Error::Type("invalid matrix multiplier".into()))
    }
}
