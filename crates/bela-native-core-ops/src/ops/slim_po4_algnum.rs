//! Compatibility wires of the AlgebraicNumber shell. Mutable frontend slots
//! are read for each operation; AlgNum is only a transient engine value.
use crate::bind::Args;
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::polys::nf_algebraic_support9 as support;
use crate::ops::polys::nf_algint_support9::none;
use crate::raw_ops::binary;
use crate::{Arith, Ctx, Result, Value};
use num_rational::BigRational;
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
use bela_polytools::numberfields::{AlgBase, AlgNum};
use bela_polytools::prelude::*;

fn expression(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    c.convert(value)
}
fn get(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    attr::get(c, value, name)
}
fn method(c: &Ctx<'_>, value: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    attr::call(c, value, name, args)
}
fn item(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    slot::get_item(c, value, &Value::int(index))
}
fn flag(c: &Ctx<'_>, value: &Value, name: &str) -> bool {
    get(c, value, name)
        .and_then(|v| c.host.truthy(&v))
        .unwrap_or(false)
}
fn values(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    iter::items(c, value)
}
fn expressions(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    let iterator = iter::of(c, value)?;
    let mut result = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        result.push(expression(c, &value)?);
    }
    Ok(result)
}
fn sympify(c: &Ctx<'_>, value: Value) -> Result<Value> {
    base::call_global(c, "sympy", "sympify", vec![value], vec![], |c, args| {
        c.host.sympify(c.core, &args[0])
    })
}
fn polys(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    keywords: Vec<(String, Value)>,
) -> Result<Value> {
    if let Some(module) = super::slim_po4_source_types::module(c, "sympy.polys")? {
        return attr::call_kw(c, &module, name, args, keywords);
    }
    if matches!(name, "minimal_polynomial" | "minpoly") {
        return support::global(c, "sympy.polys", name, args, keywords, "minimal_polynomial");
    }
    if !c.host.exports_containers() && matches!(name, "Poly" | "PurePoly") {
        return super::slim_po4_poly_input::native_construct(c, name, args, keywords);
    }
    let constructor = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys",
        name,
        Value::Class(name.into()),
    )?;
    super::slim_po4_source_types::construct(c, &constructor, args, keywords)
}
fn list(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let class = super::slim_po4_source_types::view_class(c, "list")?;
    super::slim_po4_source_types::construct(c, &class, vec![Value::List(values)], vec![])
}
pub fn poly_coeffs(c: &Ctx<'_>, polynomial: &Value) -> Result<Vec<BigRational>> {
    let polynomial = super::slim_po4_poly_input::public_value(c, polynomial.clone())?;
    let coefficients = method(c, &polynomial, "all_coeffs", vec![])?;
    let iterator = iter::of(c, &coefficients)?;
    let mut result = Vec::new();
    while let Some(coefficient) = c.host.next_object(&iterator)? {
        let coefficient = expression(c, &coefficient)?;
        let Coef::Rat(coefficient) = c.core.domain_from_sympy(&coefficient, &Dom::QQ)? else {
            unreachable!()
        };
        result.push(coefficient);
    }
    Ok(result)
}
pub fn read(c: &Ctx<'_>, value: &Value) -> Result<AlgNum> {
    let args = get(c, value, "args")?;
    let root = expression(c, &get(c, value, "root")?)?;
    let coefficients = expressions(
        c,
        &method(c, &get(c, value, "rep")?, "to_sympy_list", vec![])?,
    )?;
    let alias = get(c, value, "alias")?;
    let alias = if none(c, &alias) {
        None
    } else {
        Some(expression(c, &alias)?)
    };
    let minpoly = poly_coeffs(c, &get(c, value, "minpoly")?)?;
    let mut result = c
        .core
        .algnum_new(AlgBase::Pair(minpoly, root), Some(coefficients), alias)?;
    result.scoeffs = expressions(c, &item(c, &args, 1)?)?;
    Ok(result)
}
fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // The original constructor imports and retains the root namespace before
    // tuple probes; callbacks must not redirect later lookups to another module.
    let module = super::slim_po4_source_types::module(c, "sympy")?;
    let call = |name: &str, args: Vec<Value>, keywords: Vec<(String, Value)>| {
        if matches!(name, "sympify" | "Symbol")
            && let Some(module) = &module
        {
            return attr::call_kw(c, module, name, args, keywords);
        }
        match name {
            "sympify" => sympify(c, args[0].clone()),
            "Symbol" => support::table(c, "_symbol", vec![args[0].clone()], keywords),
            _ => polys(c, name, args, keywords),
        }
    };
    let input = a.value(0);
    let tuple_input = super::slim_po4_source_types::builtin(c, &input, "tuple")?
        || (super::slim_po4_source_types::is_basic(c, &input)? && flag(c, &input, "is_Tuple"));
    let (base, minpoly) = if tuple_input {
        let parts = values(c, &input)?;
        if parts.len() != 2 {
            return Err(Error::InvalidArgument("expected (minpoly, root)".into()).into());
        }
        let minpoly = if flag(c, &parts[0], "is_Poly") {
            parts[0].clone()
        } else {
            call("Poly", vec![parts[0].clone()], vec![])?
        };
        let root = call("sympify", vec![parts[1].clone()], vec![])?;
        (
            AlgBase::Pair(poly_coeffs(c, &minpoly)?, expression(c, &root)?),
            minpoly,
        )
    } else {
        let input = call("sympify", vec![input], vec![])?;
        if flag(c, &input, "is_AlgebraicNumber") {
            let minpoly = get(c, &input, "minpoly")?;
            (AlgBase::Num(read(c, &input)?), minpoly)
        } else {
            let generator = if none(c, &a.value(3)) {
                Value::None
            } else {
                a.value(3)
            };
            let minpoly = call(
                "minimal_polynomial",
                vec![input.clone(), generator],
                vec![("polys".into(), Value::Bool(true))],
            )?;
            (
                AlgBase::Pair(poly_coeffs(c, &minpoly)?, expression(c, &input)?),
                minpoly,
            )
        }
    };
    let coefficients = if none(c, &a.value(1)) {
        None
    } else {
        let source = a.value(1);
        let source = method(c, &source, "to_list", vec![]).unwrap_or(source);
        let iterator = iter::of(c, &source)?;
        let mut coefficients = Vec::new();
        while let Some(value) = c.host.next_object(&iterator)? {
            coefficients.push(expression(c, &call("sympify", vec![value], vec![])?)?);
        }
        Some(coefficients)
    };
    let alias = if none(c, &a.value(2)) {
        None
    } else {
        let alias = a.value(2);
        let alias = if super::slim_po4_source_types::is_basic(c, &alias)? {
            alias
        } else {
            call("Symbol", vec![alias], vec![])?
        };
        Some(expression(c, &alias)?)
    };
    let number = c.core.algnum_new(base, coefficients, alias)?;
    Ok(Value::Tuple(vec![
        Value::List(number.args(c.core).into_iter().map(Value::Expr).collect()),
        minpoly,
    ]))
}
fn minpoly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    get(c, &a.value(0), "minpoly")
}
fn rep_domain(c: &Ctx<'_>, value: &Value) -> Result<Dom> {
    let domain = method(c, &get(c, value, "minpoly")?, "get_domain", vec![])?;
    super::slim_po4_matrix_input::domain(c, &domain)
}
fn native_coefficients(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let number = read(c, value)?;
    let domain = rep_domain(c, value)?;
    Ok(Value::List(
        number
            .rep
            .iter()
            .map(|q| {
                let coefficient = domain
                    .convert_from(&Coef::Rat(q.clone()), &Dom::QQ)
                    .unwrap_or_else(|_| Coef::Rat(q.clone()));
                Value::element(&domain, coefficient)
            })
            .collect(),
    ))
}
fn native_coeffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    native_coefficients(c, &a.value(0))
}
fn rep(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let coefficients = list(
        c,
        match native_coefficients(c, &value)? {
            Value::List(items) => items,
            _ => unreachable!(),
        },
    )?;
    let domain = method(c, &get(c, &value, "minpoly")?, "get_domain", vec![])?;
    if !c.host.exports_containers() {
        return crate::ops::polys::nf_module9::table_call(
            c,
            &crate::ops::polys::dmp::NEW,
            vec![
                Value::Class("DMP".into()),
                coefficients,
                domain,
                Value::int(0),
            ],
            vec![],
        );
    }
    match super::slim_po4_source_types::global_value(
        c,
        "sympy.polys.polyclasses",
        "DMP",
        Value::Class("DMP".into()),
    ) {
        Ok(class) => {
            super::slim_po4_source_types::construct(c, &class, vec![coefficients, domain], vec![])
        }
        Err(_) => Ok(coefficients),
    }
}
fn symbolic_coefficients(c: &Ctx<'_>, number: &AlgNum) -> Vec<Value> {
    number
        .rep
        .iter()
        .map(|q| Value::Expr(c.core.domain_to_sympy(&Coef::Rat(q.clone()), &Dom::QQ)))
        .collect()
}
fn coeffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::List(symbolic_coefficients(
        c,
        &read(c, &a.value(0))?,
    )))
}
fn as_poly_value(c: &Ctx<'_>, value: &Value, variable: &Value) -> Result<Value> {
    let number = read(c, value)?;
    let coefficients = symbolic_coefficients(c, &number);
    let keywords = vec![("domain".into(), Value::Domain(Dom::QQ))];
    if !c.host.exports_containers() {
        let (kind, variable) = if !none(c, variable) {
            ("Poly", variable.clone())
        } else if let Some(alias) = &number.alias {
            ("Poly", Value::Expr(alias.clone()))
        } else {
            ("PurePoly", Value::Expr(c.core.dummy(Some("x"), &[], None)?))
        };
        return super::slim_po4_poly_input::native_construct(
            c,
            kind,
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
    if let Some(alias) = number.alias {
        let class = super::slim_po4_source_types::global_value(
            c,
            "sympy.polys",
            "Poly",
            Value::Class("Poly".into()),
        )?;
        return super::slim_po4_source_types::construct(
            c,
            &class,
            vec![list(c, coefficients)?, Value::Expr(alias)],
            keywords,
        );
    }
    let dummy = support::global(
        c,
        "sympy",
        "Dummy",
        vec![Value::str("x")],
        vec![],
        "Dummy.__new__",
    )?;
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
fn as_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    as_poly_value(c, &a.value(0), &a.value(1))
}
fn as_expr_value(c: &Ctx<'_>, value: &Value, variable: &Value) -> Result<Expr> {
    let number = read(c, value)?;
    let variable = if none(c, variable) {
        None
    } else {
        Some(expression(c, variable)?)
    };
    Ok(c.core.algnum_as_expr(&number, variable.as_ref()))
}
fn as_expr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(as_expr_value(c, &a.value(0), &a.value(1))?))
}
fn primitive(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let number = read(c, value)?;
    Ok(number.rep
        == vec![
            BigRational::from_integer(1.into()),
            BigRational::from_integer(0.into()),
        ]
        || (number.rep.len() == 1
            && c.core
                .domain_to_sympy(&Coef::Rat(number.rep[0].clone()), &Dom::QQ)
                == number.root))
}
fn is_primitive(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(primitive(c, &a.value(0))?))
}
pub fn new_object(c: &Ctx<'_>, number: &AlgNum, minpoly: Option<Value>) -> Result<Value> {
    let class = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys.numberfields.algebraicnumber",
        "AlgebraicNumber",
        Value::ClassIdentity(crate::ops::polys::nf_algebraic_number9::CLASS.identity()),
    )?;
    let root = Value::Expr(number.root.clone());
    let input = minpoly.map_or_else(
        || root.clone(),
        |minpoly| Value::Tuple(vec![minpoly, root.clone()]),
    );
    let coefficients = list(c, number.scoeffs.iter().cloned().map(Value::Expr).collect())?;
    super::slim_po4_source_types::construct(
        c,
        &class,
        vec![
            input,
            coefficients,
            number.alias.clone().map_or(Value::None, Value::Expr),
        ],
        vec![],
    )
}
fn number_class(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.class_of(value)
    } else {
        Ok(Value::ClassIdentity(
            crate::ops::polys::nf_algebraic_number9::CLASS.identity(),
        ))
    }
}
fn field_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let class = number_class(c, &value)?;
    let arguments = get(c, &value, "args")?;
    let minpoly = get(c, &value, "minpoly")?;
    let pair = Value::Tuple(vec![minpoly, item(c, &arguments, 0)?]);
    let alias = if slot::len(c, &arguments)? > 2 {
        item(c, &arguments, 2)?
    } else {
        Value::None
    };
    super::slim_po4_source_types::construct(c, &class, vec![pair, a.value(1), alias], vec![])
}
fn to_algebraic_integer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let polynomial = get(c, &value, "minpoly")?;
    let lc = method(c, &polynomial, "LC", vec![])?;
    if c.host.eq(&lc, &Value::int(1))? {
        return Ok(value);
    }
    let degree =
        super::slim_po4_source_types::signed(c, &method(c, &polynomial, "degree", vec![])?)?;
    let exponent = Value::int(degree - 1);
    let coefficient = if let Some(value) = c.host.binary_object("**", &lc, &exponent)? {
        value
    } else {
        Value::Expr(c.core.pow(&c.convert(&lc)?, &c.convert(&exponent)?)?)
    };
    let variable = get(c, &polynomial, "gen")?;
    let poly_class = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys",
        "Poly",
        Value::Class("Poly".into()),
    )?;
    let quotient = crate::raw_ops::true_divide(c, &variable, &lc)?;
    let argument = if c.host.exports_containers() {
        super::slim_po4_source_types::construct(c, &poly_class, vec![quotient], vec![])?
    } else {
        super::slim_po4_poly_input::native_construct(c, "Poly", vec![quotient], vec![])?
    };
    let composed = method(c, &polynomial, "compose", vec![argument])?;
    let minpoly = if c.host.exports_containers() {
        binary(c, Arith::Mul, &composed, &coefficient)?
    } else {
        method(c, &composed, "mul_ground", vec![coefficient])?
    };
    let root = binary(c, Arith::Mul, &lc, &item(c, &get(c, &value, "args")?, 0)?)?;
    let class = number_class(c, &value)?;
    let coefficients = method(c, &value, "coeffs", vec![])?;
    super::slim_po4_source_types::construct(
        c,
        &class,
        vec![Value::Tuple(vec![minpoly, root]), coefficients],
        vec![],
    )
}
fn minpoly_of_value(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if primitive(c, value)? {
        return get(c, value, "minpoly");
    }
    let theta = method(c, value, "primitive_element", vec![])?;
    let expression = as_expr_value(c, value, &theta)?;
    polys(
        c,
        "minpoly",
        vec![Value::Expr(expression)],
        vec![("polys".into(), Value::Bool(true))],
    )
}
fn minpoly_of_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    minpoly_of_value(c, &a.value(0))
}
fn to_root(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let radicals = super::slim_po4_source_types::boolean(c, &a.value(1), "radicals")?;
    let value = a.value(0);
    let root = item(c, &get(c, &value, "args")?, 0)?;
    if primitive(c, &value)? && !flag(c, &root, "is_AlgebraicNumber") {
        return Ok(root);
    }
    let minpoly = if none(c, &a.value(2)) {
        minpoly_of_value(c, &value)?
    } else {
        a.value(2)
    };
    let roots = attr::call_kw(
        c,
        &minpoly,
        "all_roots",
        vec![],
        vec![("radicals".into(), Value::Bool(radicals))],
    )?;
    let roots = values(c, &roots)?;
    if roots.len() == 1 {
        return Ok(roots[0].clone());
    }
    let target = as_expr_value(c, &value, &Value::None)?;
    let coefficients = poly_coeffs(c, &minpoly)?;
    for root in roots {
        if c.core
            .nf_same_root(&coefficients, &expression(c, &root)?, &target)?
        {
            return Ok(root);
        }
    }
    Ok(Value::None)
}

macro_rules! wire {
    ($id:ident, $name:literal, $parameters:expr, $kernel:ident, $doc:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy_bela._runtime.", $name),
            $parameters,
            Ty::Any,
            $kernel,
        )
        .borrow_objects()
        .source_documentation($doc);
    };
}
wire!(
    NEW,
    "_an_new",
    &[
        pos("expr", Ty::Any),
        opt("coeffs", Ty::Any, Lit::None),
        opt("alias", Ty::Any, Lit::None),
        opt("gen", Ty::Any, Lit::None)
    ],
    new,
    Some(
        "`AlgebraicNumber(expr, coeffs, alias, gen=gen)`: the arguments and the\nminimal polynomial."
    )
);
wire!(
    MINPOLY,
    "_an_minpoly",
    &[pos("a", Ty::Any)],
    minpoly,
    Some(
        "The minimal polynomial `Poly` of an `AlgebraicNumber` (kept with the\nnode, else computed again from the root)."
    )
);
wire!(
    REP,
    "_an_rep",
    &[pos("a", Ty::Any)],
    rep,
    Some("`a.rep`: a `DMP` of the reduced coefficients over the minimal\npolynomial's domain.")
);
wire!(
    NATIVE_COEFFS,
    "_an_native_coeffs",
    &[pos("a", Ty::Any)],
    native_coeffs,
    None
);
wire!(COEFFS, "_an_coeffs", &[pos("a", Ty::Any)], coeffs, None);
wire!(
    AS_POLY,
    "_an_as_poly",
    &[pos("a", Ty::Any), opt("x", Ty::Any, Lit::None)],
    as_poly,
    Some("`a.as_poly(x)`: `Poly.new(rep, x)` (the alias or a `Dummy` by default).")
);
wire!(
    AS_EXPR,
    "_an_as_expr",
    &[pos("a", Ty::Any), opt("x", Ty::Any, Lit::None)],
    as_expr,
    Some("`a.as_expr(x)`.")
);
wire!(
    IS_PRIMITIVE,
    "_an_is_primitive",
    &[pos("a", Ty::Any)],
    is_primitive,
    None
);
wire!(
    FIELD_ELEMENT,
    "_an_field_element",
    &[pos("a", Ty::Any), pos("coeffs", Ty::Any)],
    field_element,
    Some("`a.field_element(coeffs)`.")
);
wire!(
    TO_INTEGER,
    "_an_to_algebraic_integer",
    &[pos("a", Ty::Any)],
    to_algebraic_integer,
    Some("`a.to_algebraic_integer()`.")
);
wire!(
    MINPOLY_ELEMENT,
    "_an_minpoly_of_element",
    &[pos("a", Ty::Any)],
    minpoly_of_element,
    Some(
        "`a.to_primitive_element()`'s minimal polynomial and root are computed\nby the class; this is the minimal polynomial of the element."
    )
);
wire!(
    TO_ROOT,
    "_an_to_root",
    &[
        pos("a", Ty::Any),
        opt("radicals", Ty::Any, Lit::Bool(true)),
        opt("minpoly", Ty::Any, Lit::None)
    ],
    to_root,
    Some(
        "`a.to_root(radicals, minpoly)`: the root of the element's minimal\npolynomial that it is."
    )
);
crate::register_ops!(
    NEW,
    MINPOLY,
    REP,
    NATIVE_COEFFS,
    COEFFS,
    AS_POLY,
    AS_EXPR,
    IS_PRIMITIVE,
    FIELD_ELEMENT,
    TO_INTEGER,
    MINPOLY_ELEMENT,
    TO_ROOT
);
