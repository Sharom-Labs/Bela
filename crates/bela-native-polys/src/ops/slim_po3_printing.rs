//! Sparse binding strings, with runtime printing protocols outside state locks.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::base;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::OnceLock;
use bela_core::display::precedence as prec;
use bela_polys::{
    domain::Coef,
    rings::{PolyRing, SPoly, big::BigPoly},
};
use bela_polytools::bridge::gen_expr;

fn function(c: &Ctx<'_>, module: &str, name: &'static str, value: Value) -> Result<Value> {
    base::call_global(c, module, name, vec![value], vec![], |c, args| {
        let op = crate::find(name).expect("shared printing operation");
        op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
    })
}
pub fn sstr(c: &Ctx<'_>, value: &Value) -> Result<String> {
    c.host
        .to_str(&function(c, "sympy.printing.str", "sstr", value.clone())?)
}
pub fn parenthesize(c: &Ctx<'_>, value: &Value, level: f64) -> Result<String> {
    let text = sstr(c, value)?;
    if precedence(c, value)? < level {
        Ok(format!("({text})"))
    } else {
        Ok(text)
    }
}
pub fn precedence(c: &Ctx<'_>, value: &Value) -> Result<f64> {
    // The old binding called the Rust forwarding function directly, rather
    // than consulting a replacement of the public module function.
    // The composed registry is immutable. Retain the descriptor, never the
    // result of invoking it: the shared precedence op still sees live values.
    static PRECEDENCE: OnceLock<&'static Op> = OnceLock::new();
    let op =
        *PRECEDENCE.get_or_init(|| crate::find("precedence").expect("shared precedence operation"));
    let value = op.run(
        c,
        &crate::bind(op, vec![value.clone()], Vec::<(String, Value)>::new())?,
    )?;
    c.host.float(&value)
}
pub fn small(c: &Ctx<'_>, p: &SPoly) -> Result<String> {
    sparse(c, &p.ring, p.ordered_terms(), p.is_zero())
}
pub fn wide(c: &Ctx<'_>, p: &BigPoly) -> Result<String> {
    sparse(c, &p.ring, p.ordered_terms(), p.is_zero())
}
fn sparse<E: num_traits::Zero + num_traits::One + PartialOrd + std::fmt::Display>(
    c: &Ctx<'_>,
    ring: &PolyRing,
    terms: Vec<(Vec<E>, Coef)>,
    zero: bool,
) -> Result<String> {
    bela_polytools::ring_series::polynomial_print::sparse(&StringHost(c), ring, terms, zero)
}
struct StringHost<'a, 'ctx>(&'a Ctx<'ctx>);
impl bela_polytools::ring_series::polynomial_print::PolynomialStringHost for StringHost<'_, '_> {
    type Error = crate::NativeError;
    fn generator(&self, value: &bela_polys::rings::Gen) -> Result<String> {
        parenthesize(self.0, &Value::Expr(gen_expr(value)), f64::from(prec::ATOM))
    }
    fn coefficient(&self, domain: &bela_polys::domain::Dom, value: &Coef) -> Result<String> {
        sstr(self.0, &Value::element(domain, value.clone()))
    }
    fn coefficient_factor(
        &self,
        domain: &bela_polys::domain::Dom,
        value: &Coef,
    ) -> Result<String> {
        parenthesize(
            self.0,
            &Value::element(domain, value.clone()),
            f64::from(prec::MUL),
        )
    }
}
pub fn poly_value(c: &Ctx<'_>, value: &Value) -> Result<String> {
    if let Some(polynomial) =
        crate::ops::polys::sparse_element_general14::series_dictionary(c, value)?
    {
        let zero = polynomial.1.is_empty();
        return sparse(c, &polynomial.0, polynomial.1, zero);
    }
    match crate::elements::element_of(c, value)? {
        Some((_, Coef::Poly(p))) => small(c, &p),
        Some((_, Coef::BigPoly(p))) => wide(c, &p),
        _ => Err(bela_core::Error::Type("expected a PolyElement".into()).into()),
    }
}
/// A runtime replacement is a genuine string protocol, not a default
/// frontend mathematical body. Native defaults share the typed formatter.
pub fn str_protocol(c: &Ctx<'_>, value: &Value) -> Result<String> {
    if c.host.overrides(value, "__str__") {
        c.host.to_str(value)
    } else {
        poly_value(c, value)
    }
}
pub static STRING: Op = Op::method(
    "PolyElement.__str__",
    "sympy.polys.rings.PolyElement.__str__",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::str(&poly_value(c, &a.value(0))?)),
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "PolyElement.__repr__",
    "sympy.polys.rings.PolyElement.__repr__",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::str(&poly_value(c, &a.value(0))?)),
)
.borrow_objects();
// The retained carrier printed as a polynomial in sstr, not as a dictionary.
// Source-layout elements inherit dict, so expose the printing protocol before
// the printer's generic mapping branch; replacements of public sstr still run.
pub static SYMPYSTR: Op = Op::method(
    "PolyElement._sympystr",
    "sympy_bela._runtime.instance_protocol.sympy.polys.rings.PolyElement._sympystr",
    "PolyElement",
    &[pos("self", Ty::Any), pos("printer", Ty::Any)],
    Ty::Any,
    |c, a| crate::object::attr::call(c, &a.value(0), "__str__", vec![]),
)
.borrow_objects();
crate::register_ops! { STRING, REPR, SYMPYSTR }
