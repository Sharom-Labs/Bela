#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Result, Value, ValueExt};
pub fn default_matrix_rep_metadata(v: &Value) -> Result<Option<(usize, usize, bool)>> {
    Ok(match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let (r, c) = m.shape();
                Some((r, c, m.is_dense()))
            }
        }
        _ => {
            return crate::ops::polys::matrix_model_snapshot10::metadata(
                &crate::protocols::native_ctx(),
                v,
            );
        }
    })
}
pub fn default_matrix_rep_entry(v: &Value, i: usize, j: usize) -> Result<Option<Value>> {
    Ok(match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(match &**m {
                bela_polys::matrices::Rep::Dense(d) => Value::element(&d.dom, d.a[i][j].clone()),
                bela_polys::matrices::Rep::Sparse(s) => Value::element(
                    &s.dom,
                    s.a.get(&i)
                        .and_then(|r| r.get(&j))
                        .cloned()
                        .unwrap_or_else(|| s.dom.zero()),
                ),
            })
        }
        _ => {
            return crate::ops::polys::matrix_model_snapshot10::entry(
                &crate::protocols::native_ctx(),
                v,
                i,
                j,
            );
        }
    })
}
pub fn host_service(
    v: &Value,
    _host: &dyn crate::Host,
    key: &str,
    args: &[Value],
) -> Result<crate::payload::Attempt<Value>> {
    match key {
        "matrix_rep_metadata" => Ok(crate::payload::Attempt::Handled(
            default_matrix_rep_metadata(v)?
                .map(|(r, c, d)| {
                    Value::Tuple(vec![
                        Value::int(r as i64),
                        Value::int(c as i64),
                        Value::Bool(d),
                    ])
                })
                .unwrap_or(Value::None),
        )),
        "matrix_rep_entry" => Ok(crate::payload::Attempt::Handled(
            default_matrix_rep_entry(
                v,
                args[0].as_int().unwrap().to_i64().unwrap() as usize,
                args[1].as_int().unwrap().to_i64().unwrap() as usize,
            )?
            .unwrap_or(Value::None),
        )),
        _ => Ok(crate::payload::Attempt::Declined),
    }
}
