//! AGCA printer orchestration using live attributes and ordinary print callbacks.
use super::slim_pr3_support::*;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_printing::pretty::{Part, Pict, seq_layout};
use bela_printing::pretty::symbology::hobj;

/// Adapter-only picture conversion, not a host service or printer rule.
pub struct PictureCodec(pub fn(&Ctx<'_>, &Value, &Value) -> Result<Pict>);
pub fn picture_value(p: &Pict) -> Value {
    Value::Tuple(vec![Value::str(&p.s), Value::List(p.picture.iter().map(|s| Value::str(s)).collect()), Value::int(p.baseline),
        p.binding.map(Value::int).unwrap_or(Value::None),
        p.func.as_ref().map(|f| Value::Tuple(vec![picture_value(&f.0), picture_value(&f.1)])).unwrap_or(Value::None)])
}
pub fn value_picture(c: &Ctx<'_>, v: &Value) -> Result<Pict> {
    let value = |i| item(c, v, &Value::int(i));
    let binding = value(3)?;
    let func = value(4)?;
    Ok(Pict {
        s: c.string(&value(0)?, "s")?, picture: items(c, &value(1)?)?.iter().map(|v| c.string(v, "line")).collect::<Result<_>>()?,
        baseline: c.index(&value(2)?, "baseline")?,
        binding: if c.host.same_object(&binding, &Value::None) { None } else { Some(c.index(&binding, "binding")?) },
        func: if c.host.same_object(&func, &Value::None) { None } else { Some(Box::new((value_picture(c, &item(c, &func, &Value::int(0))?)?, value_picture(c, &item(c, &func, &Value::int(1))?)?))) },
    })
}
fn pict(c: &Ctx<'_>, p: &Value, x: &Value, codec: &Value) -> Result<Pict> {
    if let Value::Foreign(f) = codec {
        if let Some(codec) = f.downcast_ref::<PictureCodec>() { return (codec.0)(c, p, x); }
    }
    let value = if c.host.same_object(codec, &Value::None) { method(c, p, "_print", vec![x.clone()])? }
        else { c.host.call_object(codec, vec![p.clone(), x.clone()])? };
    value_picture(c, &value)
}
fn to_sympy(c: &Ctx<'_>, ring: &Value, xs: &Value) -> Result<Vec<Value>> {
    let f = get(c, ring, "to_sympy")?;
    let iterator = c.host.iterator(xs)?;
    let mut out = Vec::new();
    while let Some(x) = c.host.next_item(&iterator)? { out.push(c.host.call_object(&f, vec![x])?); }
    Ok(out)
}
fn ideal_gens(c: &Ctx<'_>, m: &Value) -> Result<Vec<Value>> {
    let f = get(c, &get(c, m, "ring")?, "to_sympy")?;
    let gens = get(c, &get(c, m, "_module")?, "gens")?;
    let iterator = c.host.iterator(&gens)?;
    let mut out = Vec::new();
    while let Some(g) = c.host.next_item(&iterator)? {
        let xs = items(c, &g)?;
        if xs.len() != 1 { return Err(Error::InvalidArgument(format!("too many values to unpack (expected 1, got {})", xs.len())).into()); }
        out.push(c.host.call_object(&f, vec![xs[0].clone()])?);
    }
    Ok(out)
}
fn seq(c: &Ctx<'_>, p: &Value, xs: &[Value], left: &str, right: &str, codec: &Value) -> Result<Pict> {
    let forms = xs.iter().map(|x| pict(c, p, x, codec)).collect::<Result<Vec<_>>>()?;
    Ok(seq_layout(&forms, Some(left), Some(right), ", ", true))
}
pub fn pretty(c: &Ctx<'_>, name: &str, p: &Value, m: &Value, codec: &Value) -> Result<Pict> {
    Ok(match name {
        "FreeModuleElement" => seq(c, p, &items(c, m)?, "[", "]", codec)?,
        "SubModule" => {
            let ring = get(c, m, "ring")?;
            let gens = items(c, &get(c, m, "gens")?)?.iter().map(|g| list(c, to_sympy(c, &ring, g)?)).collect::<Result<Vec<_>>>()?;
            seq(c, p, &gens, "<", ">", codec)?
        }
        "FreeModule" => pict(c, p, &get(c, m, "ring")?, codec)?.pow(&pict(c, p, &get(c, m, "rank")?, codec)?),
        "ModuleImplementedIdeal" => seq(c, p, &ideal_gens(c, m)?, "<", ">", codec)?,
        "QuotientRing" => pict(c, p, &get(c, m, "ring")?, codec)?.div(&pict(c, p, &get(c, m, "base_ideal")?, codec)?),
        "QuotientRingElement" => {
            let ring = get(c, m, "ring")?;
            let e = pict(c, p, &method(c, &ring, "to_sympy", vec![m.clone()])?, codec)?;
            e.add(&[pict(c, p, &get(c, &ring, "base_ideal")?, codec)?])
        }
        "QuotientModuleElement" => {
            let data = pict(c, p, &get(c, m, "data")?, codec)?;
            let killed = get(c, &get(c, m, "module")?, "killed_module")?;
            data.add(&[pict(c, p, &killed, codec)?])
        }
        "QuotientModule" => pict(c, p, &get(c, m, "base")?, codec)?.div(&pict(c, p, &get(c, m, "killed_module")?, codec)?),
        "MatrixHomomorphism" => {
            let mut matrix = pict(c, p, &method(c, m, "_sympy_matrix", vec![])?, codec)?;
            matrix.baseline = matrix.height() / 2;
            let dom = pict(c, p, &get(c, m, "domain")?, codec)?;
            let cod = pict(c, p, &get(c, m, "codomain")?, codec)?;
            let arrow = format!(" {}> ", hobj("-", 2));
            Pict::laid_atom(matrix.right(&[Part::Str(" : "), Part::Pict(&dom), Part::Str(&arrow), Part::Pict(&cod)]))
        }
        _ => return Err(Error::Unsupported(format!("pretty AGCA method {name}")).into()),
    })
}
fn curly(xs: &[String]) -> String { xs.iter().map(|x| format!("{{{x}}}")).collect::<Vec<_>>().join(",") }
fn angled(xs: &[String]) -> String { format!(r"\left\langle {} \right\rangle", curly(xs)) }
fn row(c: &Ctx<'_>, p: &Value, xs: &[Value]) -> Result<String> {
    let xs = xs.iter().map(|x| print(c, p, x)).collect::<Result<Vec<_>>>()?;
    Ok(format!(r"\left[ {} \right]", curly(&xs)))
}
fn latex(c: &Ctx<'_>, name: &str, p: &Value, m: &Value) -> Result<String> {
    Ok(match name {
        "PolynomialRingBase" => {
            let domain = print(c, p, &get(c, m, "domain")?)?;
            let symbols = items(c, &get(c, m, "symbols")?)?.iter().map(|s| print(c, p, s)).collect::<Result<Vec<_>>>()?;
            let inv = if c.host.truthy(&get(c, m, "is_Poly")?)? { "" } else { r"S_<^{-1}" };
            format!(r"{inv}{domain}\left[{}\right]", symbols.join(", "))
        }
        "FreeModule" => format!("{{{}}}^{{{}}}", print(c, p, &get(c, m, "ring")?)?, print(c, p, &get(c, m, "rank")?)?),
        "FreeModuleElement" => row(c, p, &items(c, m)?)?,
        "SubModule" => {
            let ring = get(c, m, "ring")?;
            let gens = items(c, &get(c, m, "gens")?)?.iter().map(|g| row(c, p, &to_sympy(c, &ring, g)?)).collect::<Result<Vec<_>>>()?;
            angled(&gens)
        }
        "SubQuotientModule" => angled(&items(c, &get(c, m, "gens")?)?.iter().map(|g| print(c, p, g)).collect::<Result<Vec<_>>>()?),
        "ModuleImplementedIdeal" => angled(&ideal_gens(c, m)?.iter().map(|g| print(c, p, g)).collect::<Result<Vec<_>>>()?),
        "QuotientRing" => format!(r"\frac{{{}}}{{{}}}", print(c, p, &get(c, m, "ring")?)?, print(c, p, &get(c, m, "base_ideal")?)?),
        "QuotientRingElement" => {
            let ring = get(c, m, "ring")?;
            format!("{{{}}} + {{{}}}", print(c, p, &method(c, &ring, "to_sympy", vec![m.clone()])?)?, print(c, p, &get(c, &ring, "base_ideal")?)?)
        }
        "QuotientModuleElement" => {
            let module = get(c, m, "module")?;
            let ring = get(c, &module, "ring")?;
            let data = row(c, p, &to_sympy(c, &ring, &get(c, m, "data")?)?)?;
            format!("{{{data}}} + {{{}}}", print(c, p, &get(c, &module, "killed_module")?)?)
        }
        "QuotientModule" => format!(r"\frac{{{}}}{{{}}}", print(c, p, &get(c, m, "base")?)?, print(c, p, &get(c, m, "killed_module")?)?),
        "MatrixHomomorphism" => format!(r"{{{}}} : {{{}}} \to {{{}}}", print(c, p, &method(c, m, "_sympy_matrix", vec![])?)?, print(c, p, &get(c, m, "domain")?)?, print(c, p, &get(c, m, "codomain")?)?),
        _ => return Err(Error::Unsupported(format!("latex AGCA method {name}")).into()),
    })
}
fn repr(c: &Ctx<'_>, name: &str, p: &Value, m: &Value) -> Result<String> {
    Ok(match name {
        "PolynomialRingBase" => {
            let class = class_name(c, m)?;
            let dom = print(c, p, &get(c, m, "domain")?)?;
            let gens = items(c, &get(c, m, "gens")?)?.iter().map(|g| print(c, p, g)).collect::<Result<Vec<_>>>()?;
            let order = c.host.to_str(&get(c, m, "order")?)?;
            let default = c.host.to_str(&get(c, m, "default_order")?)?;
            let orderstr = if order != default { format!(", order={order}") } else { String::new() };
            format!("{class}({dom}, {}{orderstr})", gens.join(", "))
        }
        "MonogenicFiniteExtension" => format!("FiniteExtension({})", c.host.to_str(&get(c, m, "modulus")?)?),
        "ExtensionElement" => format!("ExtElem({}, {})", print(c, p, &get(c, m, "rep")?)?, print(c, p, &get(c, m, "ext")?)?),
        _ => return Err(Error::Unsupported(format!("repr AGCA method {name}")).into()),
    })
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mode = c.string(&a.value(0), "mode")?; let name = c.string(&a.value(1), "name")?;
    let (p, m) = (a.value(2), a.value(3));
    Ok(Value::str(&if mode == "latex" { latex(c, &name, &p, &m)? } else { repr(c, &name, &p, &m)? }))
}
fn pretty_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(picture_value(&pretty(c, &c.string(&a.value(0), "name")?, &a.value(1), &a.value(2), &a.value(3))?))
}
pub static METHOD: Op = Op::function("slim_pr3_agca_method", "sympy_bela._runtime.slim_pr3_agca_method", &[pos("mode", Ty::Str), pos("name", Ty::Str), pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Str, run).borrow_objects();
pub static PRETTY: Op = Op::function("slim_pr3_agca_pretty", "sympy_bela._runtime.slim_pr3_agca_pretty", &[pos("name", Ty::Str), pos("printer", Ty::Any), pos("expr", Ty::Any), opt("picture_codec", Ty::Any, Lit::None)], Ty::Any, pretty_op).borrow_objects();
crate::register_ops! { METHOD, PRETTY, }
