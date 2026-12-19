//! Existing engine descriptor inputs and source substitution fallback.
use super::*;
use bela_physics::mechanics::kane::linearizer::{
    KaneLinearizerState, ZeroSubs, linearizer_inputs,
};
use bela_physics::mechanics::msubs_many;
struct SourceZeroSubs<'a, 'h>(&'a Ctx<'h>);
impl ZeroSubs for SourceZeroSubs<'_, '_> {
    type Err = crate::NativeError;
    fn zero_subs(&mut self, m: &Matrix, keys: &[Expr]) -> Result<Matrix> {
        let c = self.0;
        let zero = c.core.zero();
        let map = keys.iter().map(|k| (k.clone(), zero.clone())).collect();
        if let Some(data) = msubs_many(&m.data, &map) {
            return Ok(Matrix::new(m.rows, m.cols, data));
        }
        let d = new_dict(c)?;
        for k in keys {
            slot::set_item(c, &d, Value::Expr(k.clone()), Value::int(0))?;
        }
        engine_matrix(c, &function(c, "msubs", vec![py_matrix(c, m.clone())?, d])?)
    }
}
pub(super) fn to_linearizer(c: &Ctx<'_>, this: &Value, solver: &Value) -> Result<Value> {
    let get = |name| engine_matrix(c, &attr::get(c, this, name)?);
    let opt = |name| -> Result<Option<Matrix>> {
        let v = attr::get(c, this, name)?;
        if none(c, &v) {
            Ok(None)
        } else {
            engine_matrix(c, &v).map(Some)
        }
    };
    let (fr, frstar) = (opt("_fr")?, opt("_frstar")?);
    let empty = || Matrix::new(0, 0, vec![]);
    let (k_d, f_d) = if fr.is_some() && frstar.is_some() {
        (get("_k_d")?, get("_f_d")?)
    } else {
        (empty(), empty())
    };
    let s = KaneLinearizerState {
        fr: fr.as_ref(),
        frstar: frstar.as_ref(),
        f_h: &get("_f_h")?,
        f_nh: &get("_f_nh")?,
        k_nh: &get("_k_nh")?,
        f_dnh: &get("_f_dnh")?,
        k_dnh: &get("_k_dnh")?,
        f_k: &get("_f_k")?,
        k_ku: &get("_k_ku")?,
        k_kqdot: &get("_k_kqdot")?,
        k_d: &k_d,
        f_d: &f_d,
        q: &get("q")?,
        u: &get("u")?,
        qdot: &get("_qdot")?,
        udot: &get("_udot")?,
        qdep: &get("_qdep")?,
        udep: &get("_udep")?,
        uaux: &get("_uaux")?,
    };
    let t = c.convert(&time(c)?)?;
    let inputs = linearizer_inputs(&mut SourceZeroSubs(c), c.core, &t, &s)?;
    let mut args = Vec::with_capacity(15);
    for m in inputs.f {
        args.push(py_matrix(c, m)?);
    }
    for m in [
        inputs.q, inputs.u, inputs.q_i, inputs.q_d, inputs.u_i, inputs.u_d,
    ] {
        args.push(py_matrix(c, m)?);
    }
    args.push(source_list(
        c,
        inputs.r.data.into_iter().map(Value::Expr).collect(),
    )?);
    let cls = base::global_value(
        c,
        "sympy.physics.mechanics.linearize",
        "Linearizer",
        Value::ClassIdentity(crate::ops::slim_ph6_linearizer::CLASS.identity()),
    )?;
    base::construct(
        c,
        &cls,
        args,
        vec![("linear_solver".into(), solver.clone())],
    )
}
