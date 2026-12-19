//! Public matrices and auxiliary equations in explicit/implicit kinematics.
use super::*;
pub(super) fn formed(c: &Ctx<'_>, this: &Value) -> Result<()> {
    if !c.truthy(&attr::get(c, this, "_fr")?)? || !c.truthy(&attr::get(c, this, "_frstar")?)? {
        return Err(Error::InvalidArgument("Need to compute Fr, Fr* first.".into()).into());
    }
    Ok(())
}
pub(super) fn property(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    match kind {
        "auxiliary_eqs" => {
            formed(c, this)?;
            if !c.truthy(&attr::get(c, this, "_uaux")?)? {
                return Err(Error::InvalidArgument(
                    "No auxiliary speeds have been declared.".into(),
                )
                .into());
            }
            attr::get(c, this, "_aux_eq")
        }
        "mass_matrix_kin" => attr::get(
            c,
            this,
            if c.truthy(&attr::get(c, this, "explicit_kinematics")?)? {
                "_k_kqdot"
            } else {
                "_k_kqdot_implicit"
            },
        ),
        "forcing_kin" => {
            let (k, f) = if c.truthy(&attr::get(c, this, "explicit_kinematics")?)? {
                ("_k_ku", "_f_k")
            } else {
                ("_k_ku_implicit", "_f_k_implicit")
            };
            negative(
                c,
                &binary(
                    c,
                    Arith::Add,
                    &binary(
                        c,
                        Arith::Mul,
                        &attr::get(c, this, k)?,
                        &matrix(c, &attr::get(c, this, "u")?)?,
                    )?,
                    &attr::get(c, this, f)?,
                )?,
            )
        }
        "mass_matrix" => {
            formed(c, this)?;
            stacked(
                c,
                &[attr::get(c, this, "_k_d")?, attr::get(c, this, "_k_dnh")?],
            )
        }
        "forcing" => {
            formed(c, this)?;
            negative(
                c,
                &stacked(
                    c,
                    &[attr::get(c, this, "_f_d")?, attr::get(c, this, "_f_dnh")?],
                )?,
            )
        }
        "mass_matrix_full" => {
            formed(c, this)?;
            let o = slot::len(c, &attr::get(c, this, "u")?)?;
            let n = slot::len(c, &attr::get(c, this, "q")?)?;
            let upper = attr::call(
                c,
                &attr::get(c, this, "mass_matrix_kin")?,
                "row_join",
                vec![root_function(
                    c,
                    "zeros",
                    vec![Value::int(n as i64), Value::int(o as i64)],
                )?],
            )?;
            let lower = attr::call(
                c,
                &root_function(c, "zeros", vec![Value::int(o as i64), Value::int(n as i64)])?,
                "row_join",
                vec![attr::get(c, this, "mass_matrix")?],
            )?;
            attr::call(c, &upper, "col_join", vec![lower])
        }
        "forcing_full" => stacked(
            c,
            &[
                attr::get(c, this, "forcing_kin")?,
                attr::get(c, this, "forcing")?,
            ],
        ),
        _ => unreachable!(),
    }
}
