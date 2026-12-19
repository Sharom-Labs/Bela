//! The setup of a `Linearizer`: the time derivatives of `__init__`,
//! the permutation, block and coefficient matrices.
use super::ops::{add, columns, eye, mul, stack, stack_opt, sub, truthy, zeros};
use super::{Dims, Linear};
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use bela_matrix::prelude::CalculusContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// `permutation_matrix(orig_vec, per_vec)` of the flattened entries.
pub fn permutation_matrix(c: &Context, orig: &[Expr], per: &[Expr]) -> Result<Matrix> {
    let same = orig.iter().all(|e| per.contains(e)) && per.iter().all(|e| orig.contains(e));
    if !same {
        return Err(Error::InvalidArgument(
            "orig_vec and per_vec must be the same length, and contain the same symbols.".into(),
        ));
    }
    let n = orig.len();
    let mut p = Matrix::zeros(c, n, n);
    for (i, e) in per.iter().enumerate() {
        let j = orig.iter().position(|o| o == e).expect("checked above");
        if i >= n {
            return Err(Error::Index("Index out of range: a[...]".into()));
        }
        p.data[i * n + j] = c.one();
    }
    Ok(p)
}

/// The permutation matrices (`None` where SymPy leaves them `None`).
#[derive(Clone, Debug, Default)]
pub struct Perms {
    pub pq: Option<Matrix>,
    pub pqi: Option<Matrix>,
    pub pqd: Option<Matrix>,
    pub pu: Option<Matrix>,
    pub pui: Option<Matrix>,
    pub pud: Option<Matrix>,
    pub perm_mat: Option<Matrix>,
}

/// The partition of a vector into independent and dependent parts.
pub struct Partition<'a> {
    pub all: &'a Matrix,
    pub ind: &'a Matrix,
    pub dep: &'a Matrix,
}

/// `_form_permutation_matrices`: the parts formed before an error are
/// kept in `out` (as SymPy's attributes are).
pub fn permutations(
    c: &Context,
    d: Dims,
    q: Partition<'_>,
    u: Partition<'_>,
    out: &mut Perms,
) -> Result<()> {
    if d.n != 0 {
        let per = stack(&[q.ind, q.dep])?;
        let pq = permutation_matrix(c, &q.all.data, &per.data)?;
        out.pq = Some(pq.clone());
        if d.l > 0 {
            out.pqi = Some(columns(&pq, 0, -d.l));
            out.pqd = Some(columns(&pq, -d.l, i64::MAX));
        } else {
            out.pqi = Some(pq);
            out.pqd = Some(Matrix::new(0, 0, vec![]));
        }
    }
    if d.o != 0 {
        let per = stack(&[u.ind, u.dep])?;
        let pu = permutation_matrix(c, &u.all.data, &per.data)?;
        out.pu = Some(pu.clone());
        if d.m > 0 {
            out.pui = Some(columns(&pu, 0, -d.m));
            out.pud = Some(columns(&pu, -d.m, i64::MAX));
        } else {
            out.pui = Some(pu);
            out.pud = Some(Matrix::new(0, 0, vec![]));
        }
    }
    let z1 = zeros(c, d.o + d.k, d.n - d.l)?;
    let c1 = stack_opt(&[out.pqi.as_ref(), Some(&z1)])?;
    let z2 = zeros(c, d.n, d.o - d.m)?;
    let z3 = zeros(c, d.k, d.o - d.m)?;
    let c2 = stack_opt(&[Some(&z2), out.pui.as_ref(), Some(&z3)])?;
    out.perm_mat = Some(if truthy(&c1) {
        if truthy(&c2) { c1.row_join(&c2)? } else { c1 }
    } else {
        c2
    });
    Ok(())
}

/// The inputs of a `Linearizer`.
pub struct System<'a> {
    pub f_0: &'a Matrix,
    pub f_1: &'a Matrix,
    pub f_2: &'a Matrix,
    pub f_3: &'a Matrix,
    pub f_4: &'a Matrix,
    pub f_c: &'a Matrix,
    pub f_v: &'a Matrix,
    pub f_a: &'a Matrix,
    pub q: &'a Matrix,
    pub u: &'a Matrix,
    pub qd: &'a Matrix,
    pub ud: &'a Matrix,
    pub qd_dup: &'a Matrix,
    pub r: &'a Matrix,
    pub lams: &'a Matrix,
}

/// The block matrices of `_form_block_matrices`, in its order.
pub const BLOCK_NAMES: [&str; 13] = [
    "_M_qq", "_A_qq", "_M_uqc", "_A_uqc", "_M_uqd", "_A_uqd", "_M_uuc", "_A_uuc", "_M_uud",
    "_A_uud", "_A_qu", "_M_uld", "_B_u",
];

/// `_form_block_matrices`: the matrices of [`BLOCK_NAMES`], pushed to
/// `out` as they are formed.
pub fn blocks(c: &Context, d: Dims, s: &System<'_>, out: &mut Vec<Matrix>) -> Result<()> {
    let empty = || Matrix::new(0, 0, vec![]);
    let jac = |f: &Matrix, x: &Matrix| -> Result<Matrix> { Ok(c.matrix_jacobian(f, x)?) };
    let neg = |m: Matrix| c.matrix_neg(&m);
    let omk = d.o - d.m + d.k;
    if d.n != 0 {
        out.push(jac(s.f_0, s.qd)?);
        out.push(neg(jac(&add(c, s.f_0, s.f_1)?, s.q)?));
    } else {
        out.extend([empty(), empty()]);
    }
    if d.n != 0 && d.m != 0 {
        out.push(jac(s.f_a, s.qd_dup)?);
        out.push(neg(jac(s.f_a, s.q)?));
    } else {
        out.extend([empty(), empty()]);
    }
    if d.n != 0 && omk != 0 {
        out.push(jac(s.f_3, s.qd_dup)?);
        let f = add(c, &add(c, s.f_2, s.f_3)?, s.f_4)?;
        out.push(neg(jac(&f, s.q)?));
    } else {
        out.extend([empty(), empty()]);
    }
    if d.o != 0 && d.m != 0 {
        out.push(jac(s.f_a, s.ud)?);
        out.push(neg(jac(s.f_a, s.u)?));
    } else {
        out.extend([empty(), empty()]);
    }
    if d.o != 0 && omk != 0 {
        out.push(jac(s.f_2, s.ud)?);
        out.push(neg(jac(&add(c, s.f_2, s.f_3)?, s.u)?));
    } else {
        out.extend([empty(), empty()]);
    }
    out.push(if d.o != 0 && d.n != 0 {
        neg(jac(s.f_1, s.u)?)
    } else {
        empty()
    });
    out.push(if d.k != 0 && omk != 0 {
        jac(s.f_4, s.lams)?
    } else {
        empty()
    });
    out.push(if d.s != 0 && omk != 0 {
        neg(jac(s.f_3, s.r)?)
    } else {
        empty()
    });
    Ok(())
}

/// A `None` attribute used as a matrix.
pub(super) fn present(m: Option<&Matrix>) -> Result<&Matrix> {
    m.ok_or_else(|| Error::Type("unsupported operand type(s) for *: 'NoneType'".into()))
}

/// `_form_coefficient_matrices`: `_C_0`, `_C_1` and `_C_2`, pushed to
/// `out` as they are formed.
pub fn coefficients<L: Linear>(
    l: &mut L,
    c: &Context,
    d: Dims,
    s: &System<'_>,
    p: &Perms,
    out: &mut Vec<Matrix>,
) -> std::result::Result<(), L::Err> {
    let c0 = if d.l > 0 {
        let j = c.matrix_jacobian(s.f_c, s.q).map_err(Error::from)?;
        let pqd = present(p.pqd.as_ref())?;
        let x = l.solve(&mul(c, &j, pqd)?, &j)?;
        let inner = sub(c, &eye(c, d.n)?, &mul(c, pqd, &x)?)?;
        mul(c, &inner, present(p.pqi.as_ref())?)?
    } else {
        eye(c, d.n)?
    };
    out.push(c0);
    if d.m > 0 {
        let j = c.matrix_jacobian(s.f_v, s.u).map_err(Error::from)?;
        let pud = present(p.pud.as_ref())?;
        let temp = mul(c, &j, pud)?;
        let c1 = if d.n != 0 {
            let jq = c.matrix_jacobian(s.f_v, s.q).map_err(Error::from)?;
            let x = l.solve(&temp, &jq)?;
            mul(c, &c.matrix_neg(pud), &x)?
        } else {
            zeros(c, d.o, d.n)?
        };
        out.push(c1);
        let x = l.solve(&temp, &j)?;
        let inner = sub(c, &eye(c, d.o)?, &mul(c, pud, &x)?)?;
        out.push(mul(c, &inner, present(p.pui.as_ref())?)?);
    } else {
        out.push(zeros(c, d.o, d.n)?);
        out.push(eye(c, d.o)?);
    }
    Ok(())
}

/// `_qd`, `_ud` and `_qd_dup` of `Linearizer.__init__`: `q.diff(t)`,
/// `u.diff(t)`, and `_qd` with a new `Dummy()` for each entry that is
/// also a speed.
pub fn time_derivatives(
    c: &Context,
    q: &Matrix,
    u: &Matrix,
    t: &Expr,
) -> Result<(Matrix, Matrix, Matrix)> {
    let qd = crate::mechanics::lagrange::matrix_diff(c, q, t)?;
    let ud = crate::mechanics::lagrange::matrix_diff(c, u, t)?;
    let dup = qd
        .data
        .iter()
        .map(|v| {
            if u.data.contains(v) {
                c.dummy(None, &[], None)
            } else {
                Ok(v.clone())
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let n = dup.len();
    Ok((qd, ud, Matrix::new(n, usize::from(n > 0), dup)))
}
