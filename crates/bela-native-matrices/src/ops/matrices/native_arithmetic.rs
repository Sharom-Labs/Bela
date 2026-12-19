//! Closed matrix carriers bind to the existing matrix arithmetic kernels.
//! Runtime objects keep their own numeric slots; no matrix entries are
//! calculated here and no Python matrix implementation is called.
use crate::{Ctx, MatrixHost, Result, Value};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub(crate) fn scalar_product(
    c: &Ctx<'_>,
    scalar: &Value,
    matrix: &Value,
    left: bool,
) -> Result<Option<Value>> {
    if c.host.exports_containers()
        || !(match &(scalar) {
            Value::Bool(_) => true,
            Value::Int(_) => true,
            Value::Float(_) => true,
            Value::Expr(_) => true,
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_polys::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        })
    {
        return Ok(None);
    }
    let Some(class) = super::medium_classof::matrix_kind(matrix) else {
        return Ok(None);
    };
    let scalar = c.sympify_expr(scalar)?;
    if bela_matrices::is_matrix(&scalar) || bela_matrices::expressions::is_matrix_expr(&scalar) {
        return Ok(None);
    }
    let data = c.host.matrix(matrix)?;
    if !data.data.is_empty()
        && matches!(scalar.node(), bela_core::Node::Special(value) if value.is_boolean())
    {
        return Err(
            bela_core::Error::Type("BooleanAtom not allowed in this context.".into()).into(),
        );
    }
    Ok(Some(super::of(
        c.core.matrix_scalar_mul(&data, &scalar, left),
        class,
    )))
}

static SCALAR_PRODUCT: fn(&Ctx<'_>, &Value, &Value, bool) -> Result<Option<Value>> = scalar_product;
static SERVICE: crate::registry::Service = crate::registry::Service {
    key: "matrix.scalar-product",
    value: &SCALAR_PRODUCT,
};
static EXTENSIONS: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
