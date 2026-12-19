//! Existing explicit/expression matrix views, selected through N1 routes.
use bela_core::Expr;
use bela_matrices::expressions::{self as mx, MatClass};
use bela_native_base::payload::{Attempt, Render, ValueFlags, ValueProtocols};
use bela_native_base::registry::{ExprSelector, ExpressionRoute};
use bela_native_base::{Ctx, Result, Value};
fn render(e: &Expr, _: &Ctx<'_>, mode: Render) -> Result<String> {
    if matches!(mode, Render::Str) && mx::is_explicit(e) {
        return super::render::matrix_str(&bela_core::matrix_node::to_matrix(e)?);
    }
    Ok(bela_core::display::to_str_checked(e)?)
}
fn attribute(e: &Expr, _: &Ctx<'_>, name: &str) -> Result<Attempt<Value>> {
    if matches!(name, "rows" | "cols" | "shape") && mx::is_explicit(e) {
        return Ok(super::indexing::attribute(
            &bela_core::matrix_node::to_matrix(e)?,
            name,
        ));
    }
    Ok(match (name, mx::class(e)) {
        ("parent", Some(MatClass::MatrixSlice)) => {
            Attempt::Handled(Value::Expr(e.args()[0].clone()))
        }
        ("blocks", Some(MatClass::BlockMatrix | MatClass::BlockDiagMatrix)) => {
            Attempt::Handled(Value::Expr(mx::blockmatrix::blocks_expr(e)?))
        }
        _ => Attempt::Declined,
    })
}
fn truth(e: &Expr, _: &Ctx<'_>) -> Result<bool> {
    Ok(!bela_core::matrix_node::to_matrix(e)?.data.is_empty())
}
fn iterator(e: &Expr, _: &Ctx<'_>) -> Result<Value> {
    let matrix = bela_core::matrix_node::to_matrix(e)?;
    let mut items = matrix.data.into_iter();
    Ok(Value::iter(move || Ok(items.next().map(Value::Expr))))
}
const fn protocols(iter: Option<fn(&Expr, &Ctx<'_>) -> Result<Value>>) -> ValueProtocols<Expr> {
    ValueProtocols {
        mro: Some(bela_printing::mro::mro),
        flags: if iter.is_some() {
            ValueFlags::LEGACY_RENDER.union(ValueFlags::ITERABLE)
        } else {
            ValueFlags::LEGACY_RENDER
        },
        type_name: |e| mx::class(e).expect("matrix expression route").name(),
        class: |_| None,
        identity: |_| None,
        c_kind: |_| 0,
        render,
        to_expr: |e, c| Ok(Some(c.core.import(e)?)),
        truth: if iter.is_some() { Some(truth) } else { None },
        hash: None,
        compare: None,
        binary: None,
        unary: None,
        len: if iter.is_some() {
            Some(|e, _| Ok(bela_core::matrix_node::to_matrix(e)?.data.len()))
        } else {
            None
        },
        item: None,
        iter,
        get_attr: Some(attribute),
        call_method: None,
        copy: |e, _, _, _| Ok(Value::Expr(e.clone())),
    }
}
static EXPLICIT: ValueProtocols<Expr> = protocols(Some(iterator));
static SYMBOLIC: ValueProtocols<Expr> = protocols(None);
pub static ROUTES: &[ExpressionRoute] = &[
    ExpressionRoute {
        selector: ExprSelector::Fallback {
            key: "matrix.explicit",
            accepts: mx::is_explicit,
        },
        priority: 100,
        protocols: &EXPLICIT,
        worker_safe: |e| !e.needs_host(),
        import: None,
        legacy_render: None,
        legacy_get_attr: None,
    },
    ExpressionRoute {
        selector: ExprSelector::Fallback {
            key: "matrix.expression",
            accepts: |e| mx::class(e).is_some(),
        },
        priority: 101,
        protocols: &SYMBOLIC,
        worker_safe: |e| !e.needs_host(),
        import: None,
        legacy_render: None,
        legacy_get_attr: None,
    },
];
