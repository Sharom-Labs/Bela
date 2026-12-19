//! Pretty host-object printers, shared by both adapters.
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos, opt, Lit};
use crate::{Args, Ctx, Result, Value};
use super::slim_pr2_pretty::{encode, from_value, print};
use bela_core::Error;
use bela_printing::pretty::{Part, Pict, seq_layout, stringpict};
use bela_printing::pretty::containers::{matrix_contents, matrix_form};
use bela_printing::pretty::symbology::{self, pretty_symbol, tables};

fn setting(c: &Ctx<'_>, p: &Value, key: &str) -> Result<Value> {
    let settings = attr::get(c, p, "_settings")?;
    super::slim_pr2_settings::plain(c, base::call_on_class(c, base::Base::Named("builtins", "dict"), "get", vec![settings, Value::str(key)], vec![])?)
}
fn unicode(c: &Ctx<'_>, p: &Value) -> Result<bool> {
    Ok(c.truthy(&setting(c, p, "use_unicode")?)? || symbology::use_unicode())
}
fn seq(c: &Ctx<'_>, p: &Value, values: &[Value], left: Option<&str>, right: Option<&str>) -> Result<Pict> {
    let forms = values.iter().map(|v| print(c, p, v)).collect::<Result<Vec<_>>>()?;
    Ok(seq_layout(&forms, left, right, ", ", true))
}
fn sorted(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    let key = c.host.module_value("sympy_bela.core.sorting", "default_sort_key", Value::None)?;
    let sort = c.host.module_value("builtins", "sorted", Value::None)?;
    c.host.call_object_kw(&sort, vec![values.clone()], vec![("key".into(), key)])
}
fn size(c: &Ctx<'_>, value: &Value, _name: &str) -> Result<usize> {
    super::slim_pr2_settings::size_value(c, value)
}
fn cells(c: &Ctx<'_>, p: &Value, matrix: &Value) -> Result<Vec<Vec<Pict>>> {
    let rows = size(c, &attr::get(c, matrix, "rows")?, "rows")?;
    let cols = size(c, &attr::get(c, matrix, "cols")?, "cols")?;
    (0..rows).map(|i| (0..cols).map(|j| {
        let key = Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]);
        print(c, p, &slot::get_item(c, matrix, &key)?)
    }).collect()).collect()
}
fn function_class(c: &Ctx<'_>, p: &Value, value: &Value) -> Result<Pict> {
    let name = c.host.to_str(&attr::get(c, value, "__name__")?)?;
    let greek = |name| tables::greek(name).unwrap_or_default();
    let special = match name.as_str() {
        "KroneckerDelta" | "DiracDelta" => Some((greek("delta"), "delta")),
        "gamma" => Some((greek("Gamma"), "Gamma")),
        "lowergamma" => Some((greek("gamma"), "gamma")),
        "beta" => Some((greek("Beta"), "B")),
        "Chi" => Some((greek("Chi"), "Chi")),
        _ => None,
    };
    if let Some((u, ascii)) = special
        && let Ok(class) = c.host.module_value("sympy_bela.sympy", &name, Value::None)
        && c.host.instance_of(value, &Value::Class("builtins.type".into()))?
        && c.host.instance_of(&class, &Value::Class("builtins.type".into()))?
        && c.host.subclass_of(value, &class)?
    { return Ok(Pict::atom(if unicode(c, p)? { &u } else { ascii })); }
    Ok(Pict::atom(&pretty_symbol(&c.host.to_str(value)?, false)))
}
fn ring(c: &Ctx<'_>, p: &Value, value: &Value, left: &str, right: &str) -> Result<Pict> {
    let symbols = iter::items(c, &attr::get(c, value, "symbols")?)?;
    let mut forms = symbols.iter().map(|symbol| print(c, p, symbol)).collect::<Result<Vec<_>>>()?;
    let order = attr::get(c, value, "order")?;
    if !c.truthy(&attr::get(c, &order, "is_default")?)? {
        let order = print(c, p, &order)?;
        forms.push(Pict::laid_atom(Pict::atom("order=").right1(&order)));
    }
    let generators = seq_layout(&forms, Some(left), Some(right), ", ", true);
    let domain = print(c, p, &attr::get(c, value, "domain")?)?;
    Ok(Pict::laid_atom(generators.left1(&domain)))
}
fn object(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let p = a.value(1);
    let value = a.value(2);
    let kwargs = a.value(3);
    let pict = match name.as_str() {
        "stringPict" => from_value(c, &value)?,
        "basestring" | "FreeGroupElement" => Pict::atom(&c.host.to_str(&value)?),
        "list" => seq(c, &p, &iter::items(c, &value)?, Some("["), Some("]"))?,
        "tuple" => {
            let items = iter::items(c, &value)?;
            if items.len() == 1 {
                let form = print(c, &p, &items[0])?;
                let tuple = Pict::laid_atom(form.right1(","));
                Pict::laid_atom(tuple.parens_with(Some("("), Some(")"), true).unwrap_or_else(|| tuple.parens()))
            } else { seq(c, &p, &items, Some("("), Some(")"))? }
        }
        "dict" => {
            let keys = sorted(c, &attr::call(c, &value, "keys", vec![])?)?;
            let mut forms = Vec::new();
            for key in iter::items(c, &keys)? {
                let kp = print(c, &p, &key)?;
                let vp = print(c, &p, &slot::get_item(c, &value, &key)?)?;
                forms.push(Pict::laid_atom(stringpict::next(&[Part::Pict(&kp), Part::Str(": "), Part::Pict(&vp)])));
            }
            seq_layout(&forms, Some("{"), Some("}"), ", ", true)
        }
        "set" | "frozenset" => {
            let class = c.host.class_of(&value)?;
            let class_name = c.host.to_str(&attr::get(c, &class, "__name__")?)?;
            let frozen = c.host.instance_of(&value, &Value::Class("builtins.frozenset".into()))?;
            if !c.truthy(&value)? { Pict::atom(if frozen { "frozenset()" } else { "set()" }) } else {
                let items = iter::items(c, &sorted(c, &value)?)?;
                let body = seq(c, &p, &items, None, None)?;
                let braced = Pict::laid_atom(body.parens_with(Some("{"), Some("}"), true).unwrap_or_else(|| body.parens()));
                if !frozen { braced } else {
                    let round = Pict::laid_atom(braced.parens_with(Some("("), Some(")"), true).unwrap_or_else(|| braced.parens()));
                    Pict::laid_atom(round.left1(class_name.as_str()))
                }
            }
        }
        "matrix_contents" => matrix_contents(&cells(c, &p, &value)?),
        "MatrixBase" => {
            let get = |key: &str, default: &str| -> Result<String> {
                if super::slim_pr2_settings::nil(c, &kwargs) { return Ok(default.into()); }
                let value = base::call_on_class(c, base::Base::Named("builtins", "dict"), "get", vec![kwargs.clone(), Value::str(key)], vec![])?;
                if super::slim_pr2_settings::nil(c, &value) && !slot::contains(c, &kwargs, &Value::str(key))? { Ok(default.into()) } else { c.string(&value, key) }
            };
            let left = get("lparens", "[")?;
            let right = get("rparens", "]")?;
            matrix_form(&cells(c, &p, &value)?, &left, &right)
        }
        "NDimArray" => print(c, &p, &attr::call(c, &value, "as_immutable", vec![])?)?,
        "Cycle" => draw_cycles(c, &p, &array_form(c, &value)?, false)?,
        "Permutation" => permutation(c, &p, &value)?,
        "FunctionClass" => function_class(c, &p, &value)?,
        "IntegerRing" => Pict::atom(if unicode(c, &p)? { "ℤ" } else { "ZZ" }),
        "RationalField" => Pict::atom(if unicode(c, &p)? { "ℚ" } else { "QQ" }),
        "RealField" | "ComplexField" => {
            let (u, ascii) = if name == "RealField" { ("ℝ", "RR") } else { ("ℂ", "CC") };
            let prefix = if unicode(c, &p)? { u } else { ascii };
            let default = attr::get(c, &value, "has_default_precision")?;
            if c.truthy(&default)? { Pict::atom(prefix) } else {
                let precision = c.host.to_str(&attr::get(c, &value, "precision")?)?;
                Pict::atom(&pretty_symbol(&format!("{prefix}_{precision}"), false))
            }
        }
        "FiniteField" => {
            let modulus = c.index(&attr::get(c, &value, "mod")?, "mod")?;
            let text = if unicode(c, &p)? { format!("ℤ_{modulus}") } else { format!("GF({modulus})") };
            Pict::atom(&pretty_symbol(&text, false))
        }
        "PolynomialRing" => ring(c, &p, &value, "[", "]")?,
        "FractionField" => ring(c, &p, &value, "(", ")")?,
        "PolynomialRingBase" => {
            let mut generators = iter::items(c, &attr::get(c, &value, "symbols")?)?;
            let order = c.host.to_str(&attr::get(c, &value, "order")?)?;
            let default = c.host.to_str(&attr::get(c, &value, "default_order")?)?;
            if order != default { generators.push(Value::str(&format!("order={order}"))); }
            let generators = seq(c, &p, &generators, Some("["), Some("]"))?;
            let domain = print(c, &p, &attr::get(c, &value, "domain")?)?;
            Pict::laid_atom(generators.left1(&domain))
        }
        "PolyRing" | "FracField" | "PolyElement" | "FracElement" => {
            let sstr = c.host.module_value("sympy_bela.printing.str", "sstr", Value::None)?;
            Pict::atom(&c.host.to_str(&c.call_value(&sstr, vec![value])?)?)
        }
        "GroebnerBasis" => {
            let order = attr::get(c, &value, "order")?;
            let order_text = Value::str(&c.host.to_str(&order)?);
            let exprs = iter::items(c, &attr::get(c, &value, "exprs")?)?
                .iter()
                .map(|e| from_value(c, &attr::call_kw(c, &p, "_print_Add", vec![e.clone()], vec![("order".into(), order_text.clone())])?))
                .collect::<Result<Vec<_>>>()?;
            let mut forms = vec![seq_layout(&exprs, Some("["), Some("]"), ", ", false)];
            for g in iter::items(c, &attr::get(c, &value, "gens")?)? {
                forms.push(print(c, &p, &g)?);
            }
            let domain = print(c, &p, &attr::get(c, &value, "domain")?)?;
            forms.push(Pict::laid_atom(Pict::atom("domain=").right1(&domain)));
            let o = print(c, &p, &order)?;
            forms.push(Pict::laid_atom(Pict::atom("order=").right1(&o)));
            let s = seq_layout(&forms, Some("("), Some(")"), ", ", false);
            Pict::laid_atom(s.left1(c.host.type_name(&value).as_str()))
        }
        "DMP" | "DMF" => {
            // The polynomial as an expression (`ring.to_sympy`), else its repr.
            let ring = attr::get(c, &value, "ring").ok().filter(|r| !super::slim_pr2_settings::nil(c, r));
            let expression = ring.and_then(|r| attr::call(c, &r, "to_sympy", vec![value.clone()]).ok());
            match expression {
                Some(x) => print(c, &p, &x)?,
                None => print(c, &p, &Value::str(&c.host.repr(&value)?))?,
            }
        }
        "DiagramGrid" => {
            let cols = size(c, &attr::get(c, &value, "width")?, "width")?;
            let rows = size(c, &attr::get(c, &value, "height")?, "height")?;
            let symbol = c.host.module_value("sympy_bela.sympy", "Symbol", Value::None)?;
            let blank = c.call_value(&symbol, vec![Value::str(" ")])?;
            let mut table = Vec::with_capacity(rows);
            for i in 0..rows {
                let mut row = Vec::with_capacity(cols);
                for j in 0..cols {
                    let key = Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]);
                    let cell = slot::get_item(c, &value, &key)?;
                    let x = if c.truthy(&cell)? { cell } else { blank.clone() };
                    row.push(print(c, &p, &x)?);
                }
                table.push(row);
            }
            matrix_contents(&table)
        }
        "GeometryEntity" => from_value(c, &attr::call(c, &p, "emptyPrinter", vec![value])?)?,
        _ => return Err(Error::InvalidArgument(format!("unknown pretty object method '{name}'")).into()),
    };
    Ok(encode(&pict))
}
pub static OBJECT: Op = Op::function("slim_pr2.pretty.object", "sympy_bela._runtime.slim_pr2_pretty_object", &[
    pos("name", Ty::Any), pos("printer", Ty::Any), pos("expr", Ty::Any), opt("kwargs", Ty::Any, Lit::None),
], Ty::Any, object).borrow_objects();
crate::register_ops!(OBJECT);

pub const PERMUTATION: &str = "sympy_bela.printing.pretty.permutation-array";
fn array_form(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    let array = if matches!(value, Value::List(_) | Value::Tuple(_)) { value.clone() }
        else if let Some(snapshot) = c.host.object_snapshot(value, PERMUTATION)? { snapshot.attribute("array_form")? }
        else { attr::get(c, value, "array_form")? };
    iter::items(c, &array)?.iter().map(|value| size(c, value, "permutation point")).collect()
}
fn draw_cycles(c: &Ctx<'_>, p: &Value, array: &[usize], identity_empty: bool) -> Result<Pict> {
    let cycles = bela_combinatorics::perm::forms::cyclic_form(array);
    if array.is_empty() || (cycles.is_empty() && identity_empty) {
        return Ok(Pict::laid_atom(Pict::new("", 0).parens()));
    }
    if cycles.is_empty() {
        let form = print(c, p, &Value::int_u64((array.len() - 1) as u64))?;
        return Ok(Pict::laid_atom(form.parens()));
    }
    let mut out = Pict::new("", 0);
    for cycle in cycles {
        let parts: Vec<String> = cycle.iter().map(usize::to_string).collect();
        let text = format!("({})", parts.join(" "));
        let form = print(c, p, &Value::str(&text))?;
        out = Pict::laid_atom(out.right1(&form));
    }
    Ok(out)
}
fn permutation(c: &Ctx<'_>, p: &Value, value: &Value) -> Result<Pict> {
    let policy = c.host.module_value("sympy_bela.combinatorics.permutations", "_perm_cyclic", Value::None)?;
    let cyclic = if super::slim_pr2_settings::nil(c, &policy) { c.truthy(&setting(c, p, "perm_cyclic")?)? }
        else { c.truthy(&c.call_value(&policy, vec![p.clone()])?)? };
    let array = array_form(c, value)?;
    if cyclic { return draw_cycles(c, p, &array, true); }
    let mut out = Pict::new("", 0);
    for (upper, lower) in array.iter().enumerate() {
        let s1 = print(c, p, &Value::int_u64(upper as u64))?;
        let s2 = print(c, p, &Value::int_u64(*lower as u64))?;
        let mut column = Pict::laid_atom(s1.below1(&s2));
        if upper > 0 { column = Pict::laid_atom(column.left1(" ")); }
        out = Pict::laid_atom(out.right1(&column));
    }
    Ok(Pict::laid_atom(out.parens()))
}
