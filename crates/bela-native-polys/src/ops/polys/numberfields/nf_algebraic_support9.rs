//! Source call-site plumbing for AlgebraicNumber; no new mathematical storage.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, class, instance, iter, slot};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

pub const MODULE: &str = "sympy.core.numbers";
pub use super::nf_algint_support9::{get, method, none, owned, set};

pub fn table(c: &Ctx<'_>, name: &str, args: Vec<Value>, kw: Vec<(String, Value)>) -> Result<Value> {
    let op =
        crate::find(name).ok_or_else(|| Error::Unsupported(format!("shared operation {name}")))?;
    let bound = crate::bind(op, args, kw)?;
    op.run(c, &bound)
}
pub fn global(
    c: &Ctx<'_>,
    module: &str,
    name: &str,
    args: Vec<Value>,
    kw: Vec<(String, Value)>,
    op: &str,
) -> Result<Value> {
    base::call_global(c, module, name, args, kw.clone(), |c, args| {
        table(c, op, args, kw)
    })
}
pub fn class_method(
    c: &Ctx<'_>,
    module: &str,
    cls: &str,
    name: &str,
    args: Vec<Value>,
) -> Result<Value> {
    if c.host.exports_containers() {
        let target = base::global_value(c, module, cls, Value::Class(cls.into()))?;
        return attr::call(c, &target, name, args);
    }
    if matches!(cls, "Poly" | "PurePoly") && name == "new" {
        let __n16_source_38 = &args[0];
        let Some(rep) = crate::models::transport::dense_polynomial(&__n16_source_38) else {
            return Err(Error::Type("dense polynomial expected".into()).into());
        };
        let gens = args[1..]
            .iter()
            .map(|v| c.strict_sympify(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::poly(
            bela_polytools::poly::Poly {
                rep: rep.rep.clone(),
                gens,
                dom: rep.dom.clone(),
            },
            cls == "PurePoly",
        ));
    }
    let mut positional = vec![Value::Class(cls.into())];
    positional.extend(args);
    let receiver = if cls == "PurePoly" { "Poly" } else { cls };
    table(c, &format!("{receiver}.{name}"), positional, vec![])
}
pub fn construct(c: &Ctx<'_>, args: Vec<Value>, kw: Vec<(String, Value)>) -> Result<Value> {
    base::call_global(c, MODULE, "AlgebraicNumber", args, kw.clone(), |c, args| {
        base::construct(
            c,
            &Value::ClassIdentity(super::nf_algebraic_number9::CLASS.identity()),
            args,
            kw,
        )
    })
}
pub fn is_instance(c: &Ctx<'_>, value: &Value, module: &str, name: &str) -> Result<bool> {
    if c.host.exports_containers() {
        let cls = base::global_value(c, module, name, Value::Class(name.into()))?;
        return c.host.instance_of(value, &cls);
    }
    Ok(c.host.type_name(value) == name
        || crate::object::value::mro(value).contains(&name)
        || instance::of(value)
            .map(|s| instance::spec(&s))
            .transpose()?
            .is_some_and(|s| class::mro(s).any(|s| s.name == name)))
}
pub fn expr_sympify(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        if instance::basic(v).is_some() {
            return Ok(v.clone());
        }
        // sympify(list) converts its elements, not the container to Expr.
        // The standalone host's scalar sympifier has no list conversion.
        if let Value::List(items) = v {
            return items
                .iter()
                .map(|item| expr_sympify(c, item))
                .collect::<Result<Vec<_>>>()
                .map(owned);
        }
        if crate::object::list::of(v).is_some() {
            return iter::items(c, v)?
                .iter()
                .map(|item| expr_sympify(c, item))
                .collect::<Result<Vec<_>>>()
                .map(owned);
        }
    }
    base::call_global(c, MODULE, "sympify", vec![v.clone()], vec![], |c, args| {
        c.host.sympify(c.core, &args[0])
    })
}
pub fn tuple(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    base::call_global(
        c,
        "sympy.core.containers",
        "Tuple",
        values,
        vec![],
        |c, values| {
            let parts = values
                .iter()
                .map(|value| {
                    let converted = expr_sympify(c, value)?;
                    c.basic(&converted)
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(c.core.tuple(&parts)?))
        },
    )
}

pub fn new(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let input = a.value(1);
    // A native tuple keeps mathematical children as values, as sympify's
    // runtime tuple does (a Poly need not be converted to its expression).
    let expr = if !c.host.exports_containers() && matches!(input, Value::Tuple(_)) {
        input
    } else {
        expr_sympify(c, &input)?
    };
    let mut rep0 = Value::None;
    let mut alias0 = Value::None;
    let pair = is_instance(c, &expr, "builtins", "tuple")?
        || is_instance(c, &expr, "sympy.core.containers", "Tuple")?;
    let (minpoly, root) = if pair {
        let parts = iter::items(c, &expr)?;
        if parts.len() != 2 {
            return Err(Error::InvalidArgument(
                if parts.len() > 2 {
                    "too many values to unpack (expected 2)"
                } else {
                    "not enough values to unpack (expected 2, got 1)"
                }
                .into(),
            )
            .into());
        }
        let mut mp = parts[0].clone();
        if !c.host.truthy(&get(c, &mp, "is_Poly")?)? {
            mp = base::call_global(
                c,
                "sympy.polys.polytools",
                "Poly",
                vec![mp],
                vec![],
                |c, args| {
                    let mut positional = vec![Value::Class("Poly".into())];
                    positional.extend(args);
                    table(c, "Poly.__new__", positional, vec![])
                },
            )?;
        }
        (mp, parts[1].clone())
    } else if c.host.truthy(&get(c, &expr, "is_AlgebraicNumber")?)? {
        let mp = get(c, &expr, "minpoly")?;
        let root = get(c, &expr, "root")?;
        rep0 = get(c, &expr, "rep")?;
        alias0 = get(c, &expr, "alias")?;
        (mp, root)
    } else {
        let r#gen = a
            .varkw
            .iter()
            .find(|(k, _)| k == "gen")
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::None);
        (
            global(
                c,
                "sympy.polys.numberfields",
                "minimal_polynomial",
                vec![expr.clone(), r#gen],
                vec![("polys".into(), Value::Bool(true))],
                "minimal_polynomial",
            )?,
            expr,
        )
    };
    let dom = method(c, &minpoly, "get_domain", vec![])?;
    let coeffs = a.value(2);
    let (mut rep, mut scoeffs) = if !none(c, &coeffs) {
        let anp = is_instance(c, &coeffs, "sympy.polys.polyclasses", "ANP")?;
        let cs = if anp {
            method(c, &coeffs, "to_list", vec![])?
        } else {
            expr_sympify(c, &coeffs)?
        };
        let rep = class_method(
            c,
            "sympy.polys.polyclasses",
            "DMP",
            if anp { "from_list" } else { "from_sympy_list" },
            vec![cs.clone(), Value::int(0), dom.clone()],
        )?;
        (
            rep,
            tuple(c, iter::items(c, if anp { &cs } else { &coeffs })?)?,
        )
    } else {
        let cs = Value::List(vec![Value::int(1), Value::int(0)]);
        (
            class_method(
                c,
                "sympy.polys.polyclasses",
                "DMP",
                "from_list",
                vec![cs.clone(), Value::int(0), dom.clone()],
            )?,
            tuple(c, iter::items(c, &cs)?)?,
        )
    };
    if !none(c, &rep0) {
        let first = method(c, &rep, "to_list", vec![])?;
        let second = method(c, &rep0, "to_list", vec![])?;
        let cs = global(
            c,
            "sympy.polys.densetools",
            "dup_compose",
            vec![first, second, dom.clone()],
            vec![],
            "dup_compose",
        )?;
        rep = class_method(
            c,
            "sympy.polys.polyclasses",
            "DMP",
            "from_list",
            vec![cs.clone(), Value::int(0), dom],
        )?;
        scoeffs = tuple(c, iter::items(c, &cs)?)?;
    }
    let degree = method(c, &rep, "degree", vec![])?;
    if c.host
        .compare(">=", &degree, &method(c, &minpoly, "degree", vec![])?)?
    {
        rep = method(c, &rep, "rem", vec![get(c, &minpoly, "rep")?])?;
    }
    let mut args = vec![root.clone(), scoeffs];
    let mut alias = if c.host.truthy(&a.value(3))? {
        a.value(3)
    } else {
        alias0
    };
    if !none(c, &alias) {
        if !is_instance(c, &alias, "sympy.core.symbol", "Symbol")? {
            alias = base::call_global(
                c,
                "sympy.core.symbol",
                "Symbol",
                vec![alias],
                vec![],
                |c, args| {
                    let name = c.host.to_str(&args[0])?;
                    Ok(Value::Expr(c.core.symbol(&name)))
                },
            )?;
        }
        args.push(alias.clone());
    }
    let class = c.host.class_identity(&a.value(0))?;
    let obj = class::basic_new(c, &super::nf_algebraic_number9::CLASS, &class, &args)?;
    set(c, &obj, "rep", rep)?;
    set(c, &obj, "root", root)?;
    set(c, &obj, "alias", alias)?;
    set(c, &obj, "minpoly", minpoly)?;
    set(c, &obj, "_own_minpoly", Value::None)?;
    Ok(obj)
}

pub fn is_aliased(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    Ok(Value::Bool(!none(c, &get(c, this, "alias")?)))
}
pub fn is_primitive(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let cs = method(c, this, "coeffs", vec![])?;
    let first =
        crate::object::compare::rich_equal(c, &cs, &owned(vec![Value::int(1), Value::int(0)]))?;
    if c.host.truthy(&first)? {
        return Ok(first);
    }
    crate::object::compare::rich_equal(c, &cs, &owned(vec![get(c, this, "root")?]))
}
fn poly_new(
    c: &Ctx<'_>,
    cls: &Value,
    name: &str,
    args: impl FnOnce() -> Result<Vec<Value>>,
) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call_lazy(c, cls, "new", args);
    }
    class_method(c, "sympy.polys.polytools", name, "new", args()?)
}
pub fn as_poly(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let poly = base::global_value(
        c,
        "sympy.polys.polytools",
        "Poly",
        Value::Class("Poly".into()),
    )?;
    let pure = base::global_value(
        c,
        "sympy.polys.polytools",
        "PurePoly",
        Value::Class("PurePoly".into()),
    )?;
    let this = a.value(0);
    let x = a.value(1);
    if !none(c, &x) {
        return poly_new(c, &poly, "Poly", || Ok(vec![get(c, &this, "rep")?, x]));
    }
    if !none(c, &get(c, &this, "alias")?) {
        return poly_new(c, &poly, "Poly", || {
            Ok(vec![get(c, &this, "rep")?, get(c, &this, "alias")?])
        });
    }
    let dummy_cls = base::global_value(
        c,
        "sympy.core.symbol",
        "Dummy",
        Value::Class("Dummy".into()),
    )?;
    poly_new(c, &pure, "PurePoly", || {
        let rep = get(c, &this, "rep")?;
        let dummy = if c.host.exports_containers() {
            c.host
                .call_kw_preserving(&dummy_cls, vec![Value::str("x")], vec![])?
        } else {
            Value::Expr(c.core.dummy(Some("x"), &[], None)?)
        };
        Ok(vec![rep, dummy])
    })
}
pub fn minpoly_of_element(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if none(c, &get(c, this, "_own_minpoly")?) {
        if c.host.truthy(&get(c, this, "is_primitive_element")?)? {
            set(c, this, "_own_minpoly", get(c, this, "minpoly")?)?;
        } else {
            let theta = method(c, this, "primitive_element", vec![])?;
            let expr = method(c, this, "as_expr", vec![theta.clone()])?;
            let mp = global(
                c,
                "sympy.polys.numberfields.minpoly",
                "minpoly",
                vec![expr],
                vec![("polys".into(), Value::Bool(true))],
                "minpoly",
            )?;
            set(c, this, "_own_minpoly", mp)?;
        }
    }
    get(c, this, "_own_minpoly")
}
pub fn to_root(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let this = a.value(0);
    if c.host.truthy(&get(c, &this, "is_primitive_element")?)?
        && !is_instance(c, &get(c, &this, "root")?, MODULE, "AlgebraicNumber")?
    {
        return get(c, &this, "root");
    }
    let mp = if c.host.truthy(&a.value(2))? {
        a.value(2)
    } else {
        method(c, &this, "minpoly_of_element", vec![])?
    };
    let roots = attr::call_kw(
        c,
        &mp,
        "all_roots",
        vec![],
        vec![("radicals".into(), a.value(1))],
    )?;
    if slot::len(c, &roots)? == 1 {
        return slot::get_item(c, &roots, &Value::int(0));
    }
    let expr = method(c, &this, "as_expr", vec![])?;
    for root in iter::items(c, &roots)? {
        if c.host.truthy(&method(
            c,
            &mp,
            "same_root",
            vec![root.clone(), expr.clone()],
        )?)? {
            return Ok(root);
        }
    }
    Ok(Value::None)
}

pub use crate::raw_ops::sympified_power as power;
pub fn divide(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator("/", a, b)? {
        return Ok(value);
    }
    Ok(Value::Expr(
        c.core.div(&c.strict_sympify(a)?, &c.strict_sympify(b)?)?,
    ))
}
