//! Existing Kane active/inertia kernels with source-ordered publication.
use super::adapter::State;
use super::*;
use crate::ops::physics_vector_records::kinematics::SourceKin;
use bela_physics::mechanics::kane;
pub(super) fn fr(c: &Ctx<'_>, this: &Value, fl: &Value) -> Result<Value> {
    if !none(c, fl) && (slot::len(c, fl)? == 0 || !iterable(c, fl)?) {
        return Err(Error::InvalidArgument(
            "Force pairs must be supplied in an non-empty iterable or None.".into(),
        )
        .into());
    }
    let n = attr::get(c, this, "_inertial")?;
    let state = State::of(c, this)?;
    let fr = kane::form_fr(&mut SourceKin { c }, &n, fl, &state.view())?;
    let fr = py_matrix(c, fr)?;
    attr::set(c, this, "_forcelist", fl.clone())?;
    attr::set(c, this, "_fr", fr.clone())?;
    Ok(fr)
}
pub(super) fn frstar(c: &Ctx<'_>, this: &Value, bl: &Value) -> Result<Value> {
    if !iterable(c, bl)? {
        return Err(Error::Type("Bodies must be supplied in an iterable.".into()).into());
    }
    let n = attr::get(c, this, "_inertial")?;
    let state = State::of(c, this)?;
    let bodies = crate::context::readers::list(c, bl)?;
    let r = kane::form_frstar(&mut SourceKin { c }, &n, &bodies, &state.view())?;
    let frstar = py_matrix(c, r.frstar)?;
    attr::set(c, this, "_bodylist", bl.clone())?;
    attr::set(c, this, "_frstar", frstar.clone())?;
    attr::set(c, this, "_k_d", py_matrix(c, r.mass_matrix)?)?;
    let fr = attr::get(c, this, "_fr")?;
    let matrix_class =
        base::global_value(c, "sympy", "MatrixBase", Value::Class("MatrixBase".into()))?;
    let engine_fr = if c.host.instance_of(&fr, &matrix_class)? {
        Some(engine_matrix(c, &fr)?)
    } else {
        None
    };
    let f_d = match engine_fr {
        Some(m) if (m.rows, m.cols) == (r.non_mass.rows, r.non_mass.cols) => {
            py_matrix(c, kane::forcing_d(c.core, &m, &r.non_mass))?
        }
        _ => negative(c, &binary(c, Arith::Sub, &fr, &py_matrix(c, r.non_mass)?)?)?,
    };
    attr::set(c, this, "_f_d", own(c, f_d)?)?;
    Ok(frstar)
}
