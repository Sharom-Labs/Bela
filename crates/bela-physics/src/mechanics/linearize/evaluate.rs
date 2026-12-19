//! `Linearizer.linearize` after the setup, and the whole linearization
//! over the engine's own [`super::NativeLinear`].
use super::ops::{add, mul, stack, truthy, zeros};
use super::setup::{
    BLOCK_NAMES, Partition, Perms, System, blocks, coefficients, permutations, present,
    time_derivatives,
};
use super::{Dims, Linear, NativeLinear};
use crate::hash::ExprMap;
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};

/// `linearize(op_point, A_and_B, simplify)` after the setup: `[M, A, B]`,
/// or `[A, B]` with `A_and_B`.
#[allow(clippy::too_many_arguments)]
pub fn linearize<L: Linear>(
    l: &mut L,
    c: &Context,
    d: Dims,
    blocks: &[Matrix],
    coeffs: [&Matrix; 3],
    perm_mat: Option<&Matrix>,
    a_and_b: bool,
    simplify: bool,
) -> std::result::Result<Vec<Matrix>, L::Err> {
    let [
        m_qq,
        a_qq,
        m_uqc,
        a_uqc,
        m_uqd,
        a_uqd,
        m_uuc,
        a_uuc,
        m_uud,
        a_uud,
        a_qu,
        m_uld,
        b_u,
    ] = blocks
    else {
        return Err(Error::InvalidArgument("thirteen block matrices expected".into()).into());
    };
    let [c0, c1, c2] = coeffs;
    let empty = || Matrix::new(0, 0, vec![]);
    let (n, m, o, s, k) = (d.n, d.m, d.o, d.s, d.k);
    let omk = o - m + k;
    let unbound = |name: &str| {
        Error::UnboundLocal(format!(
            "cannot access local variable '{name}' where it is not associated with a value"
        ))
    };
    let col2 = if o != 0 {
        Some(stack(&[&zeros(c, n, o)?, m_uuc, m_uud])?)
    } else {
        None
    };
    let col3 = if k != 0 {
        Some(stack(&[&zeros(c, n + m, k)?, m_uld])?)
    } else {
        None
    };
    let col2_ = || col2.clone().ok_or_else(|| unbound("col2"));
    let col3_ = || col3.clone().ok_or_else(|| unbound("col3"));
    let mass = if n != 0 {
        let col1 = stack(&[m_qq, m_uqc, m_uqd])?;
        if o != 0 && k != 0 {
            col1.row_join(&col2_()?)
                .map_err(Error::from)?
                .row_join(&col3_()?)
                .map_err(Error::from)?
        } else if o != 0 {
            col1.row_join(&col2_()?).map_err(Error::from)?
        } else {
            col1
        }
    } else if k != 0 {
        col2_()?.row_join(&col3_()?).map_err(Error::from)?
    } else {
        col2_()?
    };
    let meq = l.msubs(&mass)?;
    let acol1 = if n != 0 {
        let mut r1 = a_qq.clone();
        if o != 0 {
            r1 = add(c, &r1, &mul(c, a_qu, c1)?)?;
        }
        let r1 = mul(c, &r1, c0)?;
        let r2 = if m != 0 {
            let mut row = a_uqc.clone();
            if o != 0 {
                row = add(c, &row, &mul(c, a_uuc, c1)?)?;
            }
            mul(c, &row, c0)?
        } else {
            empty()
        };
        let r3 = if omk != 0 {
            let mut row = a_uqd.clone();
            if o != 0 {
                row = add(c, &row, &mul(c, a_uud, c1)?)?;
            }
            mul(c, &row, c0)?
        } else {
            empty()
        };
        stack(&[&r1, &r2, &r3])?
    } else {
        empty()
    };
    let acol2 = if o != 0 {
        let a = if n != 0 { mul(c, a_qu, c2)? } else { empty() };
        let b = if m != 0 { mul(c, a_uuc, c2)? } else { empty() };
        let e = if omk != 0 {
            mul(c, a_uud, c2)?
        } else {
            empty()
        };
        stack(&[&a, &b, &e])?
    } else {
        empty()
    };
    let amat = if truthy(&acol1) {
        if truthy(&acol2) {
            acol1.row_join(&acol2).map_err(Error::from)?
        } else {
            acol1
        }
    } else {
        acol2
    };
    let aeq = l.msubs(&amat)?;
    let beq = if s != 0 && omk != 0 {
        let full = zeros(c, n + m, s)?.col_join(b_u).map_err(Error::from)?;
        l.msubs(&full)?
    } else {
        empty()
    };
    if a_and_b {
        let pt = present(perm_mat)?.transpose();
        let a = mul(c, &pt, &l.solve(&meq, &aeq)?)?;
        let b = if truthy(&beq) {
            mul(c, &pt, &l.solve(&meq, &beq)?)?
        } else {
            beq
        };
        if simplify {
            Ok(vec![l.simplify(&a)?, l.simplify(&b)?])
        } else {
            Ok(vec![a, b])
        }
    } else if simplify {
        Ok(vec![
            l.simplify(&meq)?,
            l.simplify(&aeq)?,
            l.simplify(&beq)?,
        ])
    } else {
        Ok(vec![meq, aeq, beq])
    }
}

/// The arguments of a `Linearizer`: `f_0` .. `f_a`, `q`, `u`, the
/// partitions, `r` and `lams`.
#[derive(Clone, Debug)]
pub struct Inputs {
    pub f: [Matrix; 8],
    pub q: Matrix,
    pub u: Matrix,
    pub q_i: Matrix,
    pub q_d: Matrix,
    pub u_i: Matrix,
    pub u_d: Matrix,
    pub r: Matrix,
    pub lams: Matrix,
}

/// `Linearizer(*inputs).linearize(op_point, A_and_B, simplify)` with the
/// engine's [`NativeLinear`] (the default LU solver).
pub fn linearize_native(
    c: &Context,
    t: &Expr,
    inputs: &Inputs,
    op_point: ExprMap<Expr>,
    a_and_b: bool,
    simplify: bool,
) -> Result<Vec<Matrix>> {
    let len = |m: &Matrix| (m.rows * m.cols) as i64;
    let d = Dims {
        l: len(&inputs.f[5]),
        m: len(&inputs.f[6]),
        n: len(&inputs.q),
        o: len(&inputs.u),
        s: len(&inputs.r),
        k: len(&inputs.lams),
    };
    let (qd, ud, qd_dup) = time_derivatives(c, &inputs.q, &inputs.u, t)?;
    let mut perms = Perms::default();
    permutations(
        c,
        d,
        Partition {
            all: &inputs.q,
            ind: &inputs.q_i,
            dep: &inputs.q_d,
        },
        Partition {
            all: &inputs.u,
            ind: &inputs.u_i,
            dep: &inputs.u_d,
        },
        &mut perms,
    )?;
    let f = &inputs.f;
    let s = System {
        f_0: &f[0],
        f_1: &f[1],
        f_2: &f[2],
        f_3: &f[3],
        f_4: &f[4],
        f_c: &f[5],
        f_v: &f[6],
        f_a: &f[7],
        q: &inputs.q,
        u: &inputs.u,
        qd: &qd,
        ud: &ud,
        qd_dup: &qd_dup,
        r: &inputs.r,
        lams: &inputs.lams,
    };
    let mut b = Vec::with_capacity(BLOCK_NAMES.len());
    blocks(c, d, &s, &mut b)?;
    let mut l = NativeLinear {
        context: c,
        op_point,
    };
    let mut k = Vec::with_capacity(3);
    coefficients(&mut l, c, d, &s, &perms, &mut k)?;
    linearize(
        &mut l,
        c,
        d,
        &b,
        [&k[0], &k[1], &k[2]],
        perms.perm_mat.as_ref(),
        a_and_b,
        simplify,
    )
}
