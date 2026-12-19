//! `groebner_basis(polys, *variables, monomial_order=...)`: the reduced
//! Gröbner basis of the ideal the polynomials generate, as a sequence of
//! polynomials with `.reduce(p)`, `.remainder(p)`, `.contains(p)`,
//! `.variables` and `.monomial_order`. The algorithms are the
//! engine's (`bela_polytools::groebner`); this module owns the object.
use std::sync::Arc;

use bela_core::Expr;
use bela_polytools::groebner::GroebnerBasis;

use super::ring::Floor;
use super::view::Polynomial;
use crate::payload::{
    Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
};
use crate::{Result, Value};

mod basis;
pub(crate) mod order;
mod reduce;

pub use basis::GROEBNER_BASIS;
pub use reduce::{CONTAINS, MONOMIAL_ORDER, REDUCE, REMAINDER, VARIABLES};

/// A reduced Gröbner basis and the variables (in priority order) and ring
/// floor its polynomials are viewed in.
#[derive(Debug)]
pub struct Basis {
    pub basis: GroebnerBasis,
    pub polynomials: Vec<Expr>,
    pub variables: Arc<[Expr]>,
    pub floor: Floor,
}

impl Basis {
    pub fn value(self) -> Value {
        GROEBNER.value(Arc::new(self))
    }

    /// Basis polynomial `i` as a view in the basis variables.
    fn element(&self, i: usize) -> Value {
        Polynomial {
            expression: self.polynomials[i].clone(),
            variables: self.variables.clone(),
            floor: self.floor,
        }
        .value()
    }
}

fn this(p: &Payload) -> &Basis {
    GROEBNER.borrow(p).expect("Gröbner basis descriptor")
}

fn render(p: &Payload, _: Render) -> Result<String> {
    let b = this(p);
    let shown = |e: &Expr| bela_core::display::to_str(e);
    let polys = b.polynomials.iter().map(shown).collect::<Vec<_>>();
    let vars = b.variables.iter().map(shown).collect::<Vec<_>>();
    Ok(format!(
        "GroebnerBasis([{}], {}, monomial_order='{}')",
        polys.join(", "),
        vars.join(", "),
        order::canonical(b.basis.order)
    ))
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT
        .union(ValueFlags::SEQUENCE)
        .union(ValueFlags::ITERABLE)
        .union(ValueFlags::SUPPORTS_ITERATION),
    type_name: |_| "GroebnerBasis",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 185,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: Some(|p, _| Ok(this(p).polynomials.len())),
    item: Some(|p, c, key| {
        let b = this(p);
        let i = crate::indexed::axis_index(c, key, b.polynomials.len(), false)?;
        Ok(b.element(i))
    }),
    iter: Some(|p, _| {
        let b = GROEBNER
            .retain_payload(p)
            .expect("Gröbner basis descriptor");
        let mut i = 0..b.polynomials.len();
        Ok(Value::iter(move || Ok(i.next().map(|i| b.element(i)))))
    }),
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static GROEBNER: PayloadType<Basis> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.GroebnerBasis",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(this(p), f),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |p, c| {
        for e in &this(p).polynomials {
            c.check(e)?;
        }
        Ok(())
    },
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("GroebnerBasis"),
});

/// The context of a Gröbner basis value's polynomials (adapters without a
/// context argument, such as C's sequence access, use it).
pub fn context(v: &Value) -> Option<bela_core::Context> {
    GROEBNER.get(v).map(|b| b.variables[0].context())
}

/// The receiver (`self`, slot 0) of a `GroebnerBasis` method call.
fn receiver(a: &crate::Args) -> Result<&Basis> {
    a.given(0)
        .and_then(|v| GROEBNER.get(v))
        .ok_or_else(|| bela_core::Error::Type("expected a GroebnerBasis".into()).into())
}
