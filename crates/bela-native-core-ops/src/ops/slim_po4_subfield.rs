//! Number-field source orchestration over the shared engine algorithms.
use super::slim_po4_algnum as an;
use crate::bind::Args;
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos};
use crate::ops::polys::nf_algint_support9::none;
use crate::{Ctx, Result, Value};
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    anp::AlgDom,
    domain::{Coef, Dom},
};
use bela_polytools::{numberfields::AlgNum, prelude::*};

fn flag(c: &Ctx<'_>, value: &Value) -> bool {
    attr::get(c, value, "is_AlgebraicNumber")
        .and_then(|v| c.host.truthy(&v))
        .unwrap_or(false)
}
fn class(c: &Ctx<'_>) -> Result<Value> {
    super::slim_po4_source_types::global_value(
        c,
        "sympy.polys.numberfields.algebraicnumber",
        "AlgebraicNumber",
        Value::ClassIdentity(crate::ops::polys::nf_algebraic_number9::CLASS.identity()),
    )
}
fn sympify(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(module) = super::slim_po4_source_types::module(c, "sympy")? {
        return attr::call(c, &module, "sympify", vec![value.clone()]);
    }
    base::call_global(
        c,
        "sympy",
        "sympify",
        vec![value.clone()],
        vec![],
        |c, args| c.host.sympify(c.core, &args[0]),
    )
}
fn item(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    slot::get_item(c, value, &Value::int(index))
}
fn list(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let class = super::slim_po4_source_types::view_class(c, "list")?;
    super::slim_po4_source_types::construct(c, &class, vec![Value::List(values)], vec![])
}
pub fn ext_exprs(c: &Ctx<'_>, extensions: &[Value]) -> Result<Vec<Expr>> {
    extensions
        .iter()
        .map(|value| {
            if flag(c, value) {
                let number = an::read(c, value)?;
                return Ok(if number.is_primitive() {
                    number.root
                } else {
                    c.core.algnum_as_expr(&number, None)
                });
            }
            c.convert(&sympify(c, value)?)
        })
        .collect()
}
fn listed(c: &Ctx<'_>, extension: &Value) -> Result<Vec<Value>> {
    let iterable = match attr::get(c, extension, "__iter__") {
        Ok(_) => true,
        Err(error) if c.host.is_attribute_error(&error) => false,
        Err(error) => return Err(error),
    };
    if iterable && !super::slim_po4_source_types::builtin(c, extension, "str")? {
        iter::items(c, extension)
    } else {
        Ok(vec![extension.clone()])
    }
}
pub fn minpoly_object(
    c: &Ctx<'_>,
    coefficients: &[num_rational::BigRational],
    variable: &Value,
) -> Result<Value> {
    let coefficients = coefficients
        .iter()
        .map(|q| Value::Expr(c.core.domain_to_sympy(&Coef::Rat(q.clone()), &Dom::QQ)))
        .collect();
    let keywords = vec![("domain".into(), Value::Domain(Dom::QQ))];
    if !c.host.exports_containers() {
        let (name, variable) = if !none(c, variable) {
            ("Poly", variable.clone())
        } else {
            ("PurePoly", Value::Expr(c.core.dummy(Some("x"), &[], None)?))
        };
        return super::slim_po4_poly_input::native_construct(
            c,
            name,
            vec![Value::List(coefficients), variable],
            keywords,
        );
    }
    if !none(c, variable) {
        let class = super::slim_po4_source_types::global_value(
            c,
            "sympy.polys",
            "Poly",
            Value::Class("Poly".into()),
        )?;
        return super::slim_po4_source_types::construct(
            c,
            &class,
            vec![list(c, coefficients)?, variable.clone()],
            keywords,
        );
    }
    let dummy = super::slim_po4_source_types::global_value(
        c,
        "sympy",
        "Dummy",
        Value::Class("Dummy".into()),
    )?;
    let dummy = super::slim_po4_source_types::construct(c, &dummy, vec![Value::str("x")], vec![])?;
    let class = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys",
        "PurePoly",
        Value::Class("PurePoly".into()),
    )?;
    super::slim_po4_source_types::construct(
        c,
        &class,
        vec![list(c, coefficients)?, dummy],
        keywords,
    )
}
fn alias_keyword(c: &Ctx<'_>, alias: &Value) -> Vec<(String, Value)> {
    if none(c, alias) {
        vec![]
    } else {
        vec![("alias".into(), alias.clone())]
    }
}
fn to_number_field(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = class(c)?;
    let extensions = listed(c, &a.value(0))?;
    let alias = a.value(3);
    if extensions.len() == 1 && super::slim_po4_source_types::builtin(c, &extensions[0], "tuple")? {
        return super::slim_po4_source_types::construct(
            c,
            &class,
            vec![extensions[0].clone()],
            alias_keyword(c, &alias),
        );
    }
    let expressions = ext_exprs(c, &extensions)?;
    if let [root] = expressions.as_slice()
        && none(c, &a.value(1))
        && !c.core.free_symbols(root).is_empty()
    {
        // One extension already supplies its primitive element. The public
        // AlgebraicNumber owner can keep the modulus over a symbolic coefficient
        // domain; the multi-extension QQ kernel cannot represent it.
        let variable = a.value(2);
        let generator = if none(c, &variable) {
            None
        } else {
            Some(c.sympify_expr(&variable)?)
        };
        let (expression, generator_expr) =
            c.core
                .minimal_polynomial(root, generator.as_ref(), true, None)?;
        let options = bela_polytools::options::PolyOpts {
            field: true,
            ..bela_polytools::options::PolyOpts::with_gens(&[generator_expr])
        };
        let polynomial = c.core.poly_new_opts(&expression, &options)?;
        let (_, primitive) = c.core.poly_primitive(&polynomial)?;
        let leading = c.core.poly_lc(&primitive);
        let zero = c.core.zero();
        let primitive = match c.core.is_lt(&leading, &zero) {
            Some(false) => primitive,
            Some(true) => c.core.poly_neg(&primitive),
            None => {
                return Err(Error::RelationalTruth(c.core.relational(
                    bela_core::Compound::StrictLessThan,
                    &leading,
                    &zero,
                )?)
                .into());
            }
        };
        let pair = Value::Tuple(vec![
            Value::poly(primitive, generator.is_none()),
            Value::Expr(root.clone()),
        ]);
        return super::slim_po4_source_types::construct(
            c,
            &class,
            vec![pair],
            alias_keyword(c, &alias),
        );
    }
    let (polynomial, coefficients) = c.core.nf_primitive_element(&expressions)?;
    let root = c.core.nf_combination(&coefficients, &expressions);
    let minpoly = minpoly_object(c, &polynomial, &a.value(2))?;
    let pair = Value::Tuple(vec![minpoly, Value::Expr(root.clone())]);
    if none(c, &a.value(1)) {
        return super::slim_po4_source_types::construct(
            c,
            &class,
            vec![pair],
            alias_keyword(c, &alias),
        );
    }
    let theta = sympify(c, &a.value(1))?;
    let theta = if flag(c, &theta) {
        theta
    } else {
        let mut keywords = Vec::new();
        if !none(c, &a.value(2)) {
            keywords.push(("gen".into(), a.value(2)));
        }
        keywords.extend(alias_keyword(c, &alias));
        super::slim_po4_source_types::construct(c, &class, vec![theta], keywords)?
    };
    let element = super::slim_po4_source_types::construct(c, &class, vec![pair], vec![])?;
    let coefficients = field_isomorphism_value(c, &element, &theta, true)?;
    if none(c, &coefficients) {
        let theta_root = item(c, &attr::get(c, &theta, "args")?, 0)?;
        return Err(crate::NativeError::raised(
            c,
            "sympy.polys.polyerrors",
            "IsomorphismFailed",
            vec![Value::str(&format!(
                "{} is not in a subfield of {}",
                bela_core::display::to_str(&root),
                c.host.to_str(&theta_root)?
            ))],
        ));
    }
    super::slim_po4_source_types::construct(
        c,
        &class,
        vec![theta, coefficients],
        alias_keyword(c, &alias),
    )
}
fn as_algnum(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let value = sympify(c, value)?;
    if flag(c, &value) {
        return Ok(value);
    }
    super::slim_po4_source_types::construct(c, &class(c)?, vec![value], vec![])
}
fn coefficient_list(c: &Ctx<'_>, coefficients: Option<Vec<num_rational::BigRational>>) -> Value {
    coefficients.map_or(Value::None, |coefficients| {
        Value::List(
            coefficients
                .into_iter()
                .map(|q| Value::Expr(c.core.domain_to_sympy(&Coef::Rat(q), &Dom::QQ)))
                .collect(),
        )
    })
}
fn pair(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<(AlgNum, AlgNum)> {
    let left = an::read(c, &as_algnum(c, left)?)?;
    let right = an::read(c, &as_algnum(c, right)?)?;
    Ok((left, right))
}
pub fn field_isomorphism_value(
    c: &Ctx<'_>,
    left: &Value,
    right: &Value,
    fast: bool,
) -> Result<Value> {
    let (left, right) = pair(c, left, right)?;
    Ok(coefficient_list(
        c,
        c.core.nf_field_isomorphism(&left, &right, fast)?,
    ))
}
fn field_isomorphism(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fast = super::slim_po4_source_types::boolean(c, &a.value(2), "fast")?;
    field_isomorphism_value(c, &a.value(0), &a.value(1), fast)
}
fn pslq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (left, right) = pair(c, &a.value(0), &a.value(1))?;
    Ok(coefficient_list(
        c,
        c.core.nf_field_isomorphism_pslq(&left, &right)?,
    ))
}
fn factor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (left, right) = pair(c, &a.value(0), &a.value(1))?;
    Ok(coefficient_list(
        c,
        c.core.nf_field_isomorphism_factor(&left, &right)?,
    ))
}
fn possible(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = an::read(c, &a.value(0))?;
    let right = an::read(c, &a.value(1))?;
    Ok(Value::Bool(c.core.nf_isomorphism_possible(&left, &right)?))
}
pub fn algebraic_field(c: &Ctx<'_>, extensions: &[Value], alias: &Value) -> Result<Dom> {
    if extensions.is_empty() {
        return Err(Error::InvalidArgument(
            "Cannot compute primitive element for empty extension".into(),
        )
        .into());
    }
    let mut alias = if none(c, alias) {
        Value::None
    } else {
        alias.clone()
    };
    if extensions.len() == 1 && super::slim_po4_source_types::builtin(c, &extensions[0], "tuple")? {
        let number = super::slim_po4_source_types::construct(
            c,
            &class(c)?,
            vec![extensions[0].clone()],
            alias_keyword(c, &alias),
        )?;
        let number = an::read(c, &number)?;
        let iterator = iter::of(c, &extensions[0])?;
        let _ = c.host.next_object(&iterator)?;
        let mut original = Vec::new();
        while let Some(value) = c.host.next_object(&iterator)? {
            original.push(c.convert(&value)?);
        }
        return Ok(Dom::Alg(c.core.algnum_field_orig(&number, &original)));
    }
    if none(c, &alias) && extensions.len() == 1 && flag(c, &extensions[0]) {
        let candidate = attr::get(c, &extensions[0], "alias")?;
        if !none(c, &candidate) {
            alias = candidate;
        }
    }
    let alias = if none(c, &alias) {
        None
    } else if super::slim_po4_source_types::builtin(c, &alias, "str")? {
        let symbol = super::slim_po4_source_types::global_value(
            c,
            "sympy",
            "Symbol",
            Value::Class("Symbol".into()),
        )?;
        Some(c.convert(&super::slim_po4_source_types::construct(
            c,
            &symbol,
            vec![alias],
            vec![],
        )?)?)
    } else {
        Some(c.convert(&alias)?)
    };
    let expressions = ext_exprs(c, extensions)?;
    let field = c.core.nf_algebraic_field(&expressions, alias)?;
    if extensions.len() == 1 && flag(c, &extensions[0]) {
        return Ok(Dom::Alg(
            c.core
                .alg_field_with_generator(&field, &c.convert(&extensions[0])?),
        ));
    }
    Ok(Dom::Alg(field))
}
pub fn field_ext(c: &Ctx<'_>, field: &AlgDom) -> Result<Value> {
    let number = c.core.field_algnum(field);
    let minpoly = minpoly_object(c, &number.minpoly, &Value::None)?;
    an::new_object(c, &number, Some(minpoly))
}

pub static TO_NUMBER_FIELD: Op = Op::function(
    "to_number_field",
    "sympy.polys.numberfields.subfield.to_number_field",
    &[
        pos("extension", Ty::Any),
        opt("theta", Ty::Any, Lit::None),
        kwonly("gen", Ty::Any, Lit::None),
        kwonly("alias", Ty::Any, Lit::None),
    ],
    Ty::Any,
    to_number_field,
)
.borrow_objects();
pub static FIELD_ISOMORPHISM: Op = Op::function(
    "field_isomorphism",
    "sympy.polys.numberfields.subfield.field_isomorphism",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        kwonly("fast", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    field_isomorphism,
)
.borrow_objects();
pub static FIELD_ISOMORPHISM_PSLQ: Op = Op::function(
    "field_isomorphism_pslq",
    "sympy_bela.polys.numberfields.subfield.field_isomorphism_pslq",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    pslq,
)
.borrow_objects();
pub static FIELD_ISOMORPHISM_FACTOR: Op = Op::function(
    "field_isomorphism_factor",
    "sympy_bela.polys.numberfields.subfield.field_isomorphism_factor",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    factor,
)
.borrow_objects();
pub static IS_ISOMORPHISM_POSSIBLE: Op = Op::function(
    "is_isomorphism_possible",
    "sympy_bela.polys.numberfields.subfield.is_isomorphism_possible",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    possible,
)
.borrow_objects();
crate::register_ops!(
    TO_NUMBER_FIELD,
    FIELD_ISOMORPHISM,
    FIELD_ISOMORPHISM_PSLQ,
    FIELD_ISOMORPHISM_FACTOR,
    IS_ISOMORPHISM_POSSIBLE
);
