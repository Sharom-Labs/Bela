//! Closed-form physics functions; shared binding and existing Rust kernels.
use crate::bind::Args;
use crate::op::{Lit, Ty, opt, pos, varkw};
use crate::{Ctx, Op, Result, Value};
use matrix_owner::MatrixClass;
use std::sync::Arc;
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_physics::prelude::*;
fn matrix(e: Expr) -> Result<Value> {
    Ok(matrix_owner::values::from_arc(Arc::new((
        bela_core::matrix_node::to_matrix(&e)?,
        MatrixClass::MutableDense,
    ))))
}
pub static W_WIGNER_3J: Op = Op::function(
    "wigner_3j",
    "sympy.physics.wigner.wigner_3j",
    &[
        pos("j_1", Ty::Expr),
        pos("j_2", Ty::Expr),
        pos("j_3", Ty::Expr),
        pos("m_1", Ty::Expr),
        pos("m_2", Ty::Expr),
        pos("m_3", Ty::Expr),
    ],
    Ty::Any,
    w_wigner_3j,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static W_CLEBSCH_GORDAN: Op = Op::function(
    "clebsch_gordan",
    "sympy.physics.wigner.clebsch_gordan",
    &[
        pos("j_1", Ty::Expr),
        pos("j_2", Ty::Expr),
        pos("j_3", Ty::Expr),
        pos("m_1", Ty::Expr),
        pos("m_2", Ty::Expr),
        pos("m_3", Ty::Expr),
    ],
    Ty::Any,
    w_clebsch_gordan,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static W_RACAH: Op = Op::function(
    "racah",
    "sympy.physics.wigner.racah",
    &[
        pos("aa", Ty::Expr),
        pos("bb", Ty::Expr),
        pos("cc", Ty::Expr),
        pos("dd", Ty::Expr),
        pos("ee", Ty::Expr),
        pos("ff", Ty::Expr),
        opt("prec", Ty::Expr, Lit::None),
    ],
    Ty::Any,
    w_racah,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static W_WIGNER_6J: Op = Op::function(
    "wigner_6j",
    "sympy.physics.wigner.wigner_6j",
    &[
        pos("j_1", Ty::Expr),
        pos("j_2", Ty::Expr),
        pos("j_3", Ty::Expr),
        pos("j_4", Ty::Expr),
        pos("j_5", Ty::Expr),
        pos("j_6", Ty::Expr),
        opt("prec", Ty::Expr, Lit::None),
    ],
    Ty::Any,
    w_wigner_6j,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static W_GAUNT: Op = Op::function(
    "gaunt",
    "sympy.physics.wigner.gaunt",
    &[
        pos("l_1", Ty::Expr),
        pos("l_2", Ty::Expr),
        pos("l_3", Ty::Expr),
        pos("m_1", Ty::Expr),
        pos("m_2", Ty::Expr),
        pos("m_3", Ty::Expr),
        opt("prec", Ty::Expr, Lit::None),
    ],
    Ty::Any,
    w_gaunt,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static W_REAL_GAUNT: Op = Op::function(
    "real_gaunt",
    "sympy.physics.wigner.real_gaunt",
    &[
        pos("l_1", Ty::Expr),
        pos("l_2", Ty::Expr),
        pos("l_3", Ty::Expr),
        pos("mu_1", Ty::Expr),
        pos("mu_2", Ty::Expr),
        pos("mu_3", Ty::Expr),
        opt("prec", Ty::Expr, Lit::None),
    ],
    Ty::Any,
    w_real_gaunt,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static W_WIGNER_D_SMALL: Op = Op::function(
    "wigner_d_small",
    "sympy.physics.wigner.wigner_d_small",
    &[pos("J", Ty::Expr), pos("beta", Ty::Expr)],
    Ty::Any,
    w_wigner_d_small,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static W_WIGNER_D: Op = Op::function(
    "wigner_d",
    "sympy.physics.wigner.wigner_d",
    &[
        pos("J", Ty::Expr),
        pos("alpha", Ty::Expr),
        pos("beta", Ty::Expr),
        pos("gamma", Ty::Expr),
    ],
    Ty::Any,
    w_wigner_d,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static H_R_NL: Op = Op::function(
    "physics.hydrogen.R_nl",
    "sympy.physics.hydrogen.R_nl",
    &[
        pos("n", Ty::Expr),
        pos("l", Ty::Expr),
        pos("r", Ty::Expr),
        opt("Z", Ty::Expr, Lit::Int(1)),
    ],
    Ty::Any,
    h_r_nl,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("R_nl"),
});
pub static H_PSI_NLM: Op = Op::function(
    "physics.hydrogen.Psi_nlm",
    "sympy.physics.hydrogen.Psi_nlm",
    &[
        pos("n", Ty::Expr),
        pos("l", Ty::Expr),
        pos("m", Ty::Expr),
        pos("r", Ty::Expr),
        pos("phi", Ty::Expr),
        pos("theta", Ty::Expr),
        opt("Z", Ty::Expr, Lit::Int(1)),
    ],
    Ty::Any,
    h_psi_nlm,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("Psi_nlm"),
});
pub static H_E_NL: Op = Op::function(
    "physics.hydrogen.E_nl",
    "sympy.physics.hydrogen.E_nl",
    &[pos("n", Ty::Expr), opt("Z", Ty::Expr, Lit::Int(1))],
    Ty::Any,
    h_e_nl,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("E_nl"),
});
pub static H_E_NL_DIRAC: Op = Op::function(
    "physics.hydrogen.E_nl_dirac",
    "sympy.physics.hydrogen.E_nl_dirac",
    &[
        pos("n", Ty::Expr),
        pos("l", Ty::Expr),
        opt("spin_up", Ty::Expr, Lit::Bool(true)),
        opt("Z", Ty::Expr, Lit::Int(1)),
        opt("c", Ty::Expr, Lit::Name("137.035999037000")),
    ],
    Ty::Any,
    h_e_nl_dirac,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("E_nl_dirac"),
});
pub static S_R_NL: Op = Op::function(
    "physics.sho.R_nl",
    "sympy.physics.sho.R_nl",
    &[
        pos("n", Ty::Expr),
        pos("l", Ty::Expr),
        pos("nu", Ty::Expr),
        pos("r", Ty::Expr),
    ],
    Ty::Any,
    s_r_nl,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("R_nl"),
});
pub static S_E_NL: Op = Op::function(
    "physics.sho.E_nl",
    "sympy.physics.sho.E_nl",
    &[pos("n", Ty::Expr), pos("l", Ty::Expr), pos("hw", Ty::Expr)],
    Ty::Any,
    s_e_nl,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("E_nl"),
});
pub static P_WAVEFUNCTION: Op = Op::function(
    "wavefunction",
    "sympy.physics.pring.wavefunction",
    &[pos("n", Ty::Expr), pos("x", Ty::Expr)],
    Ty::Any,
    p_wavefunction,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static M_MSIGMA: Op = Op::function(
    "msigma",
    "sympy.physics.matrices.msigma",
    &[pos("i", Ty::Expr)],
    Ty::Any,
    m_msigma,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static M_MGAMMA: Op = Op::function(
    "mgamma",
    "sympy.physics.matrices.mgamma",
    &[
        pos("mu", Ty::Expr),
        opt("lower", Ty::Expr, Lit::Bool(false)),
    ],
    Ty::Any,
    m_mgamma,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static M_PAT_MATRIX: Op = Op::function(
    "pat_matrix",
    "sympy.physics.matrices.pat_matrix",
    &[
        pos("m", Ty::Expr),
        pos("dx", Ty::Expr),
        pos("dy", Ty::Expr),
        pos("dz", Ty::Expr),
    ],
    Ty::Any,
    m_pat_matrix,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_JONES_VECTOR: Op = Op::function(
    "jones_vector",
    "sympy.physics.optics.polarization.jones_vector",
    &[pos("psi", Ty::Expr), pos("chi", Ty::Expr)],
    Ty::Any,
    o_jones_vector,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_STOKES_VECTOR: Op = Op::function(
    "stokes_vector",
    "sympy.physics.optics.polarization.stokes_vector",
    &[
        pos("psi", Ty::Expr),
        pos("chi", Ty::Expr),
        opt("p", Ty::Expr, Lit::Int(1)),
        opt("I", Ty::Expr, Lit::Int(1)),
    ],
    Ty::Any,
    o_stokes_vector,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_JONES_2_STOKES: Op = Op::function(
    "jones_2_stokes",
    "sympy.physics.optics.polarization.jones_2_stokes",
    &[pos("e", Ty::Expr)],
    Ty::Any,
    o_jones_2_stokes,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_LINEAR_POLARIZER: Op = Op::function(
    "linear_polarizer",
    "sympy.physics.optics.polarization.linear_polarizer",
    &[opt("theta", Ty::Expr, Lit::Int(0))],
    Ty::Any,
    o_linear_polarizer,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_PHASE_RETARDER: Op = Op::function(
    "phase_retarder",
    "sympy.physics.optics.polarization.phase_retarder",
    &[
        opt("theta", Ty::Expr, Lit::Int(0)),
        opt("delta", Ty::Expr, Lit::Int(0)),
    ],
    Ty::Any,
    o_phase_retarder,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_HALF_WAVE_RETARDER: Op = Op::function(
    "half_wave_retarder",
    "sympy.physics.optics.polarization.half_wave_retarder",
    &[pos("theta", Ty::Expr)],
    Ty::Any,
    o_half_wave_retarder,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_QUARTER_WAVE_RETARDER: Op = Op::function(
    "quarter_wave_retarder",
    "sympy.physics.optics.polarization.quarter_wave_retarder",
    &[pos("theta", Ty::Expr)],
    Ty::Any,
    o_quarter_wave_retarder,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_TRANSMISSIVE_FILTER: Op = Op::function(
    "transmissive_filter",
    "sympy.physics.optics.polarization.transmissive_filter",
    &[pos("T", Ty::Expr)],
    Ty::Any,
    o_transmissive_filter,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_REFLECTIVE_FILTER: Op = Op::function(
    "reflective_filter",
    "sympy.physics.optics.polarization.reflective_filter",
    &[pos("R", Ty::Expr)],
    Ty::Any,
    o_reflective_filter,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_POLARIZING_BEAM_SPLITTER: Op = Op::function(
    "polarizing_beam_splitter",
    "sympy.physics.optics.polarization.polarizing_beam_splitter",
    &[
        opt("Tp", Ty::Expr, Lit::Int(1)),
        opt("Rs", Ty::Expr, Lit::Int(1)),
        opt("Ts", Ty::Expr, Lit::Int(0)),
        opt("Rp", Ty::Expr, Lit::Int(0)),
        opt("phia", Ty::Expr, Lit::Int(0)),
        opt("phib", Ty::Expr, Lit::Int(0)),
    ],
    Ty::Any,
    o_polarizing_beam_splitter,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_MUELLER_MATRIX: Op = Op::function(
    "mueller_matrix",
    "sympy.physics.optics.polarization.mueller_matrix",
    &[pos("J", Ty::Expr)],
    Ty::Any,
    o_mueller_matrix,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_WAIST2RAYLEIGH: Op = Op::function(
    "waist2rayleigh",
    "sympy.physics.optics.gaussopt.waist2rayleigh",
    &[
        pos("w", Ty::Expr),
        pos("wavelen", Ty::Expr),
        opt("n", Ty::Expr, Lit::Int(1)),
    ],
    Ty::Any,
    o_waist2rayleigh,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_RAYLEIGH2WAIST: Op = Op::function(
    "rayleigh2waist",
    "sympy.physics.optics.gaussopt.rayleigh2waist",
    &[pos("z_r", Ty::Expr), pos("wavelen", Ty::Expr)],
    Ty::Any,
    o_rayleigh2waist,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_GAUSSIAN_CONJ: Op = Op::function(
    "gaussian_conj",
    "sympy.physics.optics.gaussopt.gaussian_conj",
    &[
        pos("s_in", Ty::Expr),
        pos("z_r_in", Ty::Expr),
        pos("f", Ty::Expr),
    ],
    Ty::Any,
    o_gaussian_conj,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_CONJUGATE_GAUSS_BEAMS: Op = Op::function(
    "conjugate_gauss_beams",
    "sympy.physics.optics.gaussopt.conjugate_gauss_beams",
    &[
        pos("wavelen", Ty::Expr),
        pos("waist_in", Ty::Expr),
        pos("waist_out", Ty::Expr),
        varkw("kwargs"),
    ],
    Ty::Any,
    o_conjugate_gauss_beams,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_MIRROR_FORMULA: Op = Op::function(
    "mirror_formula",
    "sympy.physics.optics.utils.mirror_formula",
    &[
        opt("focal_length", Ty::Expr, Lit::None),
        opt("u", Ty::Expr, Lit::None),
        opt("v", Ty::Expr, Lit::None),
    ],
    Ty::Any,
    o_mirror_formula,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_LENS_FORMULA: Op = Op::function(
    "lens_formula",
    "sympy.physics.optics.utils.lens_formula",
    &[
        opt("focal_length", Ty::Expr, Lit::None),
        opt("u", Ty::Expr, Lit::None),
        opt("v", Ty::Expr, Lit::None),
    ],
    Ty::Any,
    o_lens_formula,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_HYPERFOCAL_DISTANCE: Op = Op::function(
    "hyperfocal_distance",
    "sympy.physics.optics.utils.hyperfocal_distance",
    &[pos("f", Ty::Expr), pos("N", Ty::Expr), pos("c", Ty::Expr)],
    Ty::Any,
    o_hyperfocal_distance,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_TRANSVERSE_MAGNIFICATION: Op = Op::function(
    "transverse_magnification",
    "sympy.physics.optics.utils.transverse_magnification",
    &[pos("si", Ty::Expr), pos("so", Ty::Expr)],
    Ty::Any,
    o_transverse_magnification,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});

fn exprs<const N: usize>(ctx: &Ctx<'_>, a: &Args) -> Result<[Expr; N]> {
    Ok((0..N)
        .map(|i| a.expr(ctx, i))
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .expect("fixed arity"))
}
fn precision(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Option<i64>> {
    if a.value(i).is_none() {
        Ok(None)
    } else {
        Ok(Some(a.int(ctx, i)?))
    }
}
fn half(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    Ok(match v {
        Value::Int(i) => {
            use num_traits::ToPrimitive;
            let half = num_rational::BigRational::new(i.to_big(), 2.into())
                .to_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| {
                    Error::Overflow("integer division result too large for a float".into())
                })?;
            ctx.core.float(half)
        }
        Value::Bool(b) => ctx.core.float(if *b { 0.5 } else { 0.0 }),
        Value::Float(f) => ctx.core.float(*f / 2.0),
        v => ctx.core.div(&ctx.sympify_expr(v)?, &ctx.core.integer(2))?,
    })
}
fn matrix_index(ctx: &Ctx<'_>, v: &Value, allowed: &[i64], message: &str) -> Result<i64> {
    for i in allowed {
        if ctx.host.eq(v, &Value::int(*i))? {
            return Ok(*i);
        }
    }
    Err(Error::Index(message.into()).into())
}
fn mirror_lens(ctx: &Ctx<'_>, a: &Args, lens: bool) -> Result<Value> {
    if (0..3)
        .map(|i| a.truthy(ctx, i))
        .collect::<Result<Vec<_>>>()?
        .iter()
        .all(|b| *b)
    {
        return Err(Error::InvalidArgument("Please provide only two parameters".into()).into());
    }
    let f = a.opt_expr(ctx, 0)?;
    let u = a.opt_expr(ctx, 1)?;
    let v = a.opt_expr(ctx, 2)?;
    Ok(Value::Expr(ctx.core.optics_mirror_lens(
        lens,
        f.as_ref(),
        u.as_ref(),
        v.as_ref(),
    )?))
}
fn conjugate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varkw.len() != 1 {
        return Err(
            Error::InvalidArgument("The function expects only one named argument".into()).into(),
        );
    }
    let (key, val) = &a.varkw[0];
    if key == "dist" || key == "s_in" {
        return Err(Error::NotImplemented(
            "
Currently only focal length is supported as a parameter"
                .into(),
        )
        .into());
    }
    if key != "f" {
        return Err(Error::InvalidArgument(
            "
The functions expects the focal length as a named argument"
                .into(),
        )
        .into());
    }
    let r = ctx.core.optics_conjugate_gauss_beams(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
        &ctx.sympify_expr(val)?,
    )?;
    Ok(Value::Tuple(r.into_iter().map(Value::Expr).collect()))
}
fn w_wigner_3j(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.wigner_3j(&exprs::<6>(ctx, a)?)?))
}
fn w_clebsch_gordan(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.clebsch_gordan(&exprs::<6>(ctx, a)?)?))
}
fn w_racah(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        ctx.core
            .racah(&exprs::<6>(ctx, a)?, precision(ctx, a, 6)?)?,
    ))
}
fn w_wigner_6j(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        ctx.core
            .wigner_6j(&exprs::<6>(ctx, a)?, precision(ctx, a, 6)?)?,
    ))
}
fn w_gaunt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        ctx.core
            .gaunt(&exprs::<6>(ctx, a)?, precision(ctx, a, 6)?)?,
    ))
}
fn w_real_gaunt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        ctx.core
            .real_gaunt(&exprs::<6>(ctx, a)?, precision(ctx, a, 6)?)?,
    ))
}
fn w_wigner_d_small(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let j = a.expr(ctx, 0)?;
    Ok(Value::Expr(
        ctx.core
            .wigner_d_small_matrix(&j, &half(ctx, &a.value(1))?)?,
    ))
}
fn w_wigner_d(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let [j, alpha, _, gamma] = exprs::<4>(ctx, a)?;
    Ok(Value::Expr(ctx.core.wigner_d(
        &j,
        &alpha,
        &half(ctx, &a.value(2))?,
        &gamma,
    )?))
}
fn h_r_nl(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.hydrogen_r_nl(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
        &a.expr(ctx, 3)?,
    )?))
}
fn h_psi_nlm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.hydrogen_psi_nlm(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
        &a.expr(ctx, 3)?,
        &a.expr(ctx, 4)?,
        &a.expr(ctx, 5)?,
        &a.expr(ctx, 6)?,
    )?))
}
fn h_e_nl(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        ctx.core.hydrogen_e_nl(&a.expr(ctx, 0)?, &a.expr(ctx, 1)?)?,
    ))
}
fn h_e_nl_dirac(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = a.expr(ctx, 0)?;
    let l = a.expr(ctx, 1)?;
    let z = a.expr(ctx, 3)?;
    let c = if a.given(4).is_none() {
        ctx.sympify_expr(&Value::str("137.035999037"))?
    } else {
        a.expr(ctx, 4)?
    };
    Ok(Value::Expr(ctx.core.hydrogen_e_nl_dirac(
        &n,
        &l,
        a.truthy(ctx, 2)?,
        matches!(a.value(2), Value::Bool(false)),
        &z,
        &c,
    )?))
}
fn s_r_nl(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.sho_r_nl(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
        &a.expr(ctx, 3)?,
    )?))
}
fn s_e_nl(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.sho_e_nl(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
    )?))
}
fn p_wavefunction(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        ctx.core
            .pring_wavefunction(&a.expr(ctx, 0)?, &a.expr(ctx, 1)?)?,
    ))
}
fn m_msigma(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.physics_pauli(matrix_index(
        ctx,
        &a.value(0),
        &[1, 2, 3],
        "Invalid Pauli index",
    )?)?)
}
fn m_mgamma(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.physics_dirac(
        matrix_index(ctx, &a.value(0), &[0, 1, 2, 3, 5], "Invalid Dirac index")?,
        a.truthy(ctx, 1)?,
    )?)
}
fn m_pat_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.physics_parallel_axis(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
        &a.expr(ctx, 3)?,
    )?)
}
fn o_jones_vector(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(
        ctx.core
            .optics_jones_vector(&a.expr(ctx, 0)?, &a.expr(ctx, 1)?)?,
    )
}
fn o_stokes_vector(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.optics_stokes_vector(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
        &a.expr(ctx, 3)?,
    )?)
}
fn o_jones_2_stokes(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = match a.value(0) {
        Value::List(v) | Value::Tuple(v) => v
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?,
        v => crate::matrix_support::matrix_of(ctx, &v)?.data,
    };
    matrix(ctx.core.optics_jones_2_stokes(&v)?)
}
fn o_linear_polarizer(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.optics_linear_polarizer(&a.expr(ctx, 0)?)?)
}
fn o_phase_retarder(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(
        ctx.core
            .optics_phase_retarder(&a.expr(ctx, 0)?, &a.expr(ctx, 1)?)?,
    )
}
fn o_half_wave_retarder(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.optics_half_wave_retarder(&a.expr(ctx, 0)?)?)
}
fn o_quarter_wave_retarder(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.optics_quarter_wave_retarder(&a.expr(ctx, 0)?)?)
}
fn o_transmissive_filter(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.optics_transmissive_filter(&a.expr(ctx, 0)?)?)
}
fn o_reflective_filter(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(ctx.core.optics_reflective_filter(&a.expr(ctx, 0)?)?)
}
fn o_polarizing_beam_splitter(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix(
        ctx.core
            .optics_polarizing_beam_splitter(&exprs::<6>(ctx, a)?)?,
    )
}
fn o_mueller_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.optics_mueller_matrix(
        &crate::matrix_support::matrix_of(ctx, &a.value(0))?,
    )?))
}
fn o_waist2rayleigh(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.optics_waist2rayleigh(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
    )?))
}
fn o_rayleigh2waist(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.optics_rayleigh2waist(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
    )?))
}
fn o_gaussian_conj(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Tuple(
        ctx.core
            .optics_gaussian_conj(&a.expr(ctx, 0)?, &a.expr(ctx, 1)?, &a.expr(ctx, 2)?)?
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
fn o_conjugate_gauss_beams(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    conjugate(ctx, a)
}
fn o_mirror_formula(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    mirror_lens(ctx, a, false)
}
fn o_lens_formula(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    mirror_lens(ctx, a, true)
}
fn o_hyperfocal_distance(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.optics_hyperfocal_distance(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
        &a.expr(ctx, 2)?,
    )?))
}
fn o_transverse_magnification(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.optics_transverse_magnification(
        &a.expr(ctx, 0)?,
        &a.expr(ctx, 1)?,
    )?))
}

pub static COHERENT_STATE: Op = Op::function(
    "coherent_state",
    "sympy.physics.qho_1d.coherent_state",
    &[pos("n", Ty::Expr), pos("alpha", Ty::Expr)],
    Ty::Expr,
    coherent_state,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
fn coherent_state(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        ctx.core
            .qho_coherent_state(&a.expr(ctx, 0)?, &a.expr(ctx, 1)?)?,
    ))
}
pub static MDFT: Op = Op::function(
    "mdft",
    "sympy.physics.matrices.mdft",
    &[pos("n", Ty::Expr)],
    Ty::Matrix,
    mdft,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
fn mdft(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ctx.host.deprecation_warning(
        "
The sympy.physics.matrices.mdft method is deprecated. Use
sympy.DFT(n).as_explicit() instead.
",
        "1.9",
        "deprecated-physics-mdft",
        2,
    )?;
    let dft = bela_matrices::expressions::fourier::new(ctx.core, &a.expr(ctx, 0)?, false)?;
    matrix(bela_matrices::expressions::matexpr::as_explicit(&dft)?)
}

pub static O_GEOMETRIC_CONJ_AB: Op = Op::function(
    "geometric_conj_ab",
    "sympy.physics.optics.gaussopt.geometric_conj_ab",
    &[pos("a", Ty::Expr), pos("b", Ty::Expr)],
    Ty::Expr,
    |ctx, a| {
        Ok(Value::Expr(ctx.core.optics_geometric_conj_ab(
            &a.expr(ctx, 0)?,
            &a.expr(ctx, 1)?,
        )?))
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
pub static O_GEOMETRIC_CONJ_AF: Op = Op::function(
    "geometric_conj_af",
    "sympy.physics.optics.gaussopt.geometric_conj_af",
    &[pos("a", Ty::Expr), pos("f", Ty::Expr)],
    Ty::Expr,
    |ctx, a| {
        Ok(Value::Expr(ctx.core.optics_geometric_conj_af(
            &a.expr(ctx, 0)?,
            &a.expr(ctx, 1)?,
        )?))
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});
