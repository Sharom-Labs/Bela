//! `LagrangesMethod` over the engine's own [`FrameGraph`].
use super::{
    Constraints, Eoms, LinearizerState, column, constraint_terms, finish, forcing_full,
    forcing_term, kinetic_terms, linearizer_inputs, mass_matrix, mass_matrix_full, matrix_diff,
};
use crate::matrix_data::Matrix;
use crate::mechanics::native::Load;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::vector::{FrameGraph, FrameId};
use crate::{Context, Expr, Result};

/// Everything `LagrangesMethod` forms over a [`FrameGraph`].
#[derive(Clone, Debug)]
pub struct LagrangeEquations {
    /// `q`, `u` (`q'`), `_hol_coneqs` and `coneqs`, columns.
    pub q: Matrix,
    pub qdots: Matrix,
    pub hol_coneqs: Matrix,
    pub coneqs: Matrix,
    /// The multiplier terms, with constraints.
    pub constraints: Option<Constraints>,
    pub term1: Matrix,
    pub term2: Matrix,
    pub term3: Matrix,
    pub term4: Matrix,
    pub eoms: Eoms,
    pub mass_matrix: Matrix,
    pub forcing: Matrix,
    pub mass_matrix_full: Matrix,
    pub forcing_full: Matrix,
}

/// `LagrangesMethod(L, q, forcelist=loads, frame=inertial,
/// hol_coneqs=hol, nonhol_coneqs=nonhol).form_lagranges_equations()` and
/// its matrices. Loads need an inertial frame (SymPy's `TypeError`
/// otherwise).
pub fn lagranges_equations(
    g: &mut FrameGraph,
    inertial: Option<FrameId>,
    lagrangian: &Expr,
    q: &[Expr],
    loads: &[Load],
    hol: &[Expr],
    nonhol: &[Expr],
) -> Result<LagrangeEquations> {
    let c = g.context().clone();
    let t = g.time().clone();
    let qdots = q
        .iter()
        .map(|e| c.derivative(e, &[(t.clone(), c.one())], true))
        .collect::<Result<Vec<_>>>()?;
    let qdds = qdots
        .iter()
        .map(|e| c.derivative(e, &[(t.clone(), c.one())], true))
        .collect::<Result<Vec<_>>>()?;
    let mut con = matrix_diff(&c, &column(hol), &t)?.data;
    con.extend_from_slice(nonhol);
    let coneqs = column(&con);
    let n = q.len();
    let l = Matrix::new(1, 1, vec![lagrangian.clone()]);
    let (term1, term2) = kinetic_terms(&c, &l, q, &qdots, &t)?;
    let constraints = if coneqs.data.is_empty() {
        None
    } else {
        Some(constraint_terms(&c, &coneqs, &qdots, &qdds, &t)?)
    };
    let term3 = match &constraints {
        Some(k) => k.term3.clone(),
        None => Matrix::zeros(&c, n, 1),
    };
    let term4 = if loads.is_empty() {
        Matrix::zeros(&c, n, 1)
    } else {
        let Some(frame) = inertial else {
            return Err(crate::Error::Type(
                "A ReferenceFrame must be supplied".into(),
            ));
        };
        forcing_term(g, &frame, &loads.to_vec(), &qdots)?
    };
    let eoms = finish(&c, &term1, &term2, &term3, &term4, &qdds)?;
    let mm = mass_matrix(&eoms.m_d, constraints.as_ref().map(|k| &k.lam_coeffs))?;
    let forcing = eoms.f_d.clone();
    let ff = forcing_full(
        &column(&qdots),
        &forcing,
        constraints.as_ref().map(|k| &k.f_cd),
    )?;
    let mmf = mass_matrix_full(
        &c,
        n,
        coneqs.data.len(),
        &mm,
        constraints.as_ref().map(|k| &k.m_cd),
    )?;
    Ok(LagrangeEquations {
        q: column(q),
        qdots: column(&qdots),
        hol_coneqs: column(hol),
        coneqs,
        constraints,
        term1,
        term2,
        term3,
        term4,
        eoms,
        mass_matrix: mm,
        forcing,
        mass_matrix_full: mmf,
        forcing_full: ff,
    })
}

impl LagrangeEquations {
    /// `to_linearizer(q_ind, qd_ind, q_dep, qd_dep)` of these equations.
    pub fn linearizer_inputs(
        &self,
        c: &Context,
        t: &Expr,
        q_i: Matrix,
        u_i: Matrix,
        q_d: Matrix,
        u_d: Matrix,
    ) -> Result<crate::mechanics::linearize::Inputs> {
        let empty = Matrix::new(0, 0, vec![]);
        let s = LinearizerState {
            q: &self.q,
            qdots: &self.qdots,
            lam_vec: self.constraints.as_ref().map_or(&empty, |k| &k.lam_vec),
            hol_coneqs: &self.hol_coneqs,
            coneqs: &self.coneqs,
            term1: &self.term1,
            term2: &self.term2,
            term3: &self.term3,
            term4: &self.term4,
        };
        linearizer_inputs(c, t, &s, q_i, u_i, q_d, u_d)
    }
}
