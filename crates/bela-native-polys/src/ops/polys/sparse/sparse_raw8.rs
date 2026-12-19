//! Domain-free sparse transpose using retained mapping data, not MatrixRep.
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Ty, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static SDM_TRANSPOSE: Op = Op::function(
    "sdm_transpose",
    "sympy.polys.matrices.sdm.sdm_transpose",
    &[pos("M", Ty::Any)],
    Ty::Any,
    sdm_transpose,
)
.borrow_objects();

fn items(c: &Ctx<'_>, mapping: &Value) -> Result<Value> {
    if matches!(mapping, Value::Dict(_)) {
        return crate::container_protocol::mapping_iter(
            mapping,
            crate::container_protocol::Projection::Items,
        );
    }
    if let Some(object) = c.host.shared_object(mapping)?
        && object.typed::<crate::shared_map::Mapping>().is_some()
    {
        return crate::container_protocol::mapping_iter(
            &Value::Shared(object),
            crate::container_protocol::Projection::Items,
        );
    }
    let function = c.host.borrow_attr(mapping, "items")?;
    let view = c.host.call_object(&function, vec![])?;
    c.host.iterator(&view)
}
fn dictionary(c: &Ctx<'_>, entries: Vec<(Value, Value)>) -> Result<Value> {
    if c.host.runtime_mapping_keys() {
        return c.host.dictionary(entries);
    }
    let state = crate::shared_map::new();
    for (key, value) in entries {
        crate::shared_map::set(c.host, &state, key, value)?;
    }
    Ok(Value::Shared(state.object()))
}
fn unpack_pair(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let entries = if let Some(entries) = c.host.exact_unpack_items(value)? {
        entries
    } else {
        let iterator = c.host.unpack_iterator(value)?;
        let mut entries = vec![];
        while entries.len() < 3 {
            let Some(value) = c.host.next_object(&iterator)? else {
                break;
            };
            entries.push(value);
        }
        entries
    };
    if entries.len() != 2 {
        return Err(bela_core::Error::Unpack {
            expected: 2,
            got: entries.len(),
        }
        .into());
    }
    Ok(entries)
}
fn sdm_transpose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let out = dictionary(c, vec![])?;
    let rows = items(c, &a.value(0))?;
    while let Some(pair) = c.host.next_object(&rows)? {
        let pair = unpack_pair(c, &pair)?;
        let i = &pair[0];
        let entries = items(c, &pair[1])?;
        while let Some(pair) = c.host.next_object(&entries)? {
            let pair = unpack_pair(c, &pair)?;
            let (j, value) = (&pair[0], &pair[1]);
            let update = c
                .host
                .item_object(c, &out, j)
                .and_then(|row| c.host.mutable_mapping_set(&row, i, value));
            if let Err(error) = update {
                if !c.host.is_key_error(&error) {
                    return Err(error);
                }
                let row = dictionary(c, vec![(i.clone(), value.clone())])?;
                c.host.mutable_mapping_set(&out, j, &row)?;
            }
        }
    }
    // Portable native builders are implementation storage, not result types.
    // Runtime dictionaries already retain their exact keys/values and aliases.
    if let Value::Shared(object) = &out
        && let Some(state) = object.typed::<crate::shared_map::Mapping>()
    {
        let mut rows = vec![];
        for (key, value) in crate::shared_map::items(&state)? {
            let Value::Shared(object) = value else {
                unreachable!()
            };
            let row = object
                .typed::<crate::shared_map::Mapping>()
                .expect("owned row");
            rows.push((key, Value::Dict(crate::shared_map::items(&row)?)));
        }
        return Ok(Value::Dict(rows));
    }
    Ok(out)
}
crate::register_ops! { SDM_TRANSPOSE }
