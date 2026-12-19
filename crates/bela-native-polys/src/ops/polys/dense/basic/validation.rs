use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn rec_validate(
    ctx: &Ctx<'_>,
    f: &Value,
    g: &Value,
    i: i64,
    k: Option<&Dom>,
    levels: &mut std::collections::BTreeSet<i64>,
) -> Result<()> {
    let Value::List(it) = g else {
        if let Some(k) = k
            && !crate::elements::of_type(ctx, k, g)?
        {
            return Err(NativeError::Core(Error::Type(format!(
                "{} in {} in not of type {}",
                ctx.host.to_str(g)?,
                ctx.host.to_str(f)?,
                crate::elements::type_repr(&crate::value::Element {
                    rational_source: Default::default(),
                    parent: None,
                    dom: k.clone(),
                    coef: k.zero(),
                })
            ))));
        }
        levels.insert(i - 1);
        return Ok(());
    };
    if it.is_empty() {
        levels.insert(i);
        return Ok(());
    }
    for c in it {
        rec_validate(ctx, f, c, i + 1, k, levels)?;
    }
    Ok(())
}

fn rec_strip(ctx: &Ctx<'_>, g: &Value, v: i64) -> Result<Value> {
    if v == 0 {
        return strip0(ctx, g);
    }
    let it = items(ctx, g)?
        .iter()
        .map(|c| rec_strip(ctx, c, v - 1))
        .collect::<Result<Vec<_>>>()?;
    strip_u(ctx, &Value::List(it), v)
}

pub fn validate(ctx: &Ctx<'_>, f: &Value, k: Option<Value>) -> Result<Value> {
    let k = match k {
        Some(k) => Some(super::super::super::domains::dom(ctx, &k)?),
        None => None,
    };
    let mut levels = std::collections::BTreeSet::new();
    rec_validate(ctx, f, f, 0, k.as_ref(), &mut levels)?;
    if levels.len() != 1 {
        return Err(NativeError::Core(Error::InvalidArgument(
            "invalid data structure for a multivariate polynomial".into(),
        )));
    }
    let u = *levels.iter().next().unwrap();
    Ok(Value::Tuple(vec![rec_strip(ctx, f, u)?, int(u)]))
}
