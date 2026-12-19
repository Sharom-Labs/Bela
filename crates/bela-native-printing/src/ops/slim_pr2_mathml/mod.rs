//! MathML host-object printing through the ordinary object protocol.
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_printing::mathml::{Element, Xml, slim_pr2 as layout};

fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    match iterator {
        Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)(),
        _ => c.host.next_object(iterator),
    }
}
fn size(c: &Ctx<'_>, value: &Value, _name: &str) -> Result<usize> {
    super::slim_pr2_settings::size_value(c, value)
}

/// Convert a user printer's DOM result without serializing it. Raw SymPy
/// Text nodes remain raw, while minidom Text nodes retain their escaping.
pub fn from_dom(c: &Ctx<'_>, node: &Value) -> Result<Xml> {
    let kind = match attr::get(c, node, "nodeType") {
        Ok(value) => {
            let kind = super::slim_pr2_settings::index_value(c, &value)?;
            if !(0..=255).contains(&kind) {
                return Err(Error::Overflow(if kind < 0 {
                    "can't convert negative int to unsigned".into()
                } else { "out of range integral type conversion attempted".into() }).into());
            }
            kind
        },
        Err(error) if c.host.is_attribute_error(&error) => {
            let class = c.host.class_of(node)?;
            let name = c.host.to_str(&attr::get(c, &class, "__name__")?)?;
            return Err(Error::Type(format!("a MathML printer method returned {name}, not an XML node")).into());
        }
        Err(error) => return Err(error),
    };
    match kind {
        1 => {
            let tag = c.string(&attr::get(c, node, "tagName")?, "tagName")?;
            let attributes = attr::get(c, node, "attributes")?;
            let items = attr::call(c, &attributes, "items", vec![])?;
            let mut attrs = Vec::new();
            for item in iter::items(c, &items)? {
                let key = slot::get_item(c, &item, &Value::int(0))?;
                let value = slot::get_item(c, &item, &Value::int(1))?;
                attrs.push((c.string(&key, "attribute name")?, c.string(&value, "attribute value")?));
            }
            let kids = attr::get(c, node, "childNodes")?;
            let mut children = Vec::new();
            let iterator = iter::of(c, &kids)?;
            while let Some(child) = next(c, &iterator)? {
                children.push(from_dom(c, &child)?);
            }
            Ok(Xml::Element(Element { tag, attrs, children }))
        }
        3 => {
            let data = c.string(&attr::get(c, node, "data")?, "data")?;
            let text = c.host.module_value("xml.dom.minidom", "Text", Value::None)?;
            let own = attr::get(c, &text, "writexml")?;
            let class = c.host.class_of(node)?;
            let writexml = attr::get(c, &class, "writexml")?;
            Ok(Xml::Text { data, escaped: c.host.same_object(&own, &writexml) })
        }
        _ => {
            let data = attr::call(c, node, "toxml", vec![])?;
            Ok(Xml::text(&c.string(&data, "XML")?))
        }
    }
}
fn print(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<Xml> {
    from_dom(c, &attr::call(c, printer, "_print", vec![value.clone()])?)
}
fn presentation(c: &Ctx<'_>, printer: &Value) -> Result<bool> {
    match attr::get(c, printer, "_bela_native") {
        Ok(value) => Ok(c.string_value(&value).as_deref() == Some("mathml_presentation")),
        Err(error) if c.host.is_attribute_error(&error) => Ok(false),
        Err(error) => Err(error),
    }
}
fn tag(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<String> {
    let tag = attr::call(c, printer, "mathml_tag", vec![value.clone()])?;
    c.string(&tag, "mathml_tag")
}
fn object(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let printer = a.value(1);
    let value = a.value(2);
    let xml = match name.as_str() {
        "int" => Xml::leaf(&tag(c, &printer, &value)?, &c.host.to_str(&value)?),
        "bool" | "NoneType" => Xml::leaf("mi", &tag(c, &printer, &value)?),
        "list" => {
            let mut xml = Xml::el("list");
            for item in iter::items(c, &value)? { xml.push(print(c, &printer, &item)?); }
            xml
        }
        "tuple" | "set" | "frozenset" => {
            let (left, right, items) = if name == "tuple" {
                ("(", ")", value.clone())
            } else {
                let sort = c.host.module_value("builtins", "sorted", Value::None)?;
                let key = c.host.module_value("sympy_bela.core.sorting", "default_sort_key", Value::None)?;
                let sorted = c.host.call_object_kw(&sort, vec![value.clone()], vec![("key".into(), key)])?;
                ("{", "}", sorted)
            };
            let children = iter::items(c, &items)?.iter()
                .map(|item| print(c, &printer, item)).collect::<Result<Vec<_>>>()?;
            layout::separated(left, right, children)
        }
        "MatrixBase" => {
            let rows = size(c, &attr::get(c, &value, "rows")?, "rows")?;
            let cols = size(c, &attr::get(c, &value, "cols")?, "cols")?;
            let is_presentation = presentation(c, &printer)?;
            let table = layout::matrix(rows, cols, is_presentation, |i, j| {
                let item = slot::get_item(c, &value, &Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]))?;
                print(c, &printer, &item)
            })?;
            if is_presentation {
                let settings = attr::get(c, &printer, "_settings")?;
                let settings = resolve_settings(c, &settings)?;
                layout::delimit_matrix(table, &settings.mat_delim)
            } else { table }
        }
        _ => return Err(Error::InvalidArgument(format!("unknown MathML object method '{name}'")).into()),
    };
    Ok(encode(&xml))
}

/// A transport-only tagged tuple; DOM creation stays at the adapter boundary.
fn encode(xml: &Xml) -> Value {
    match xml {
        Xml::Text { data, escaped } => Value::Tuple(vec![
            Value::str("text"), Value::str(data), Value::Bool(*escaped),
        ]),
        Xml::Element(element) => Value::Tuple(vec![
            Value::str("element"), Value::str(&element.tag),
            Value::List(element.attrs.iter().map(|(k, v)| Value::Tuple(vec![Value::str(k), Value::str(v)])).collect()),
            Value::List(element.children.iter().map(encode).collect()),
        ]),
    }
}

pub static OBJECT: Op = Op::function("slim_pr2.mathml.object", "sympy_bela._runtime.slim_pr2_mathml_object", &[pos("name", Ty::Any), pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Any, object).borrow_objects();
crate::register_ops!(OBJECT, TAG, PRETTY, SPLIT, SEPARATED, PAREN);

pub fn resolve_settings(c: &Ctx<'_>, settings: &Value) -> Result<bela_printing::mathml::MathmlSettings> {
    use bela_core::display::PrintOrder;
    use bela_printing::mathml::{MathmlSettings, MulSymbol};
    let mut out = MathmlSettings::default();
    let items = base::call_on_class(c, base::Base::Named("builtins", "dict"), "items", vec![settings.clone()], vec![])?;
    let iterator = iter::of(c, &items)?;
    while let Some(item) = next(c, &iterator)? {
        let key = slot::get_item(c, &item, &Value::int(0))?;
        let value = slot::get_item(c, &item, &Value::int(1))?;
        match c.string(&key, "setting")?.as_str() {
            "order" => {
                let name = if super::slim_pr2_settings::nil(c, &value) { None } else { Some(c.string(&value, "order")?) };
                out.old_order = name.as_deref() == Some("old");
                out.order = PrintOrder::from_name(name.as_deref()).ok_or_else(|| Error::InvalidArgument(format!(
                    "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {name:?}"
                )))?;
            }
            "fold_frac_powers" => out.fold_frac_powers = c.truthy(&value)?,
            "fold_short_frac" => out.fold_short_frac = c.truthy(&value)?,
            "ln_notation" => out.ln_notation = c.truthy(&value)?,
            "mat_delim" => out.mat_delim = c.string_value(&value).unwrap_or_else(|| "(".into()),
            "mat_symbol_style" => out.mat_symbol_bold = c.string_value(&value).as_deref() == Some("bold"),
            "mul_symbol" => out.mul_symbol = if super::slim_pr2_settings::nil(c, &value) { MulSymbol::Invisible } else {
                match c.string_value(&value) {
                    Some(text) => MulSymbol::Str(text),
                    None => MulSymbol::Invalid,
                }
            },
            "root_notation" => out.root_notation = c.truthy(&value)?,
            "mul_symbol_mathml_numbers" => out.mul_symbol_numbers = c.host.to_str(&value)?,
            "disable_split_super_sub" => out.disable_split_super_sub = c.truthy(&value)?,
            _ => {}
        }
    }
    Ok(out)
}

fn mathml_tag(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let printer = a.value(0);
    let class = c.host.class_of(&a.value(1))?;
    let mro = attr::get(c, &class, "__mro__")?;
    let mut names = Vec::new();
    for class in iter::items(c, &mro)? {
        names.push(c.host.to_str(&attr::get(c, &class, "__name__")?)?);
    }
    let settings = resolve_settings(c, &attr::get(c, &printer, "_settings")?)?;
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let tag = bela_printing::mathml::tags::tag_from_mro(
        presentation(c, &printer)?, refs[0], &refs[1..], &settings,
    ).ok_or_else(|| Error::Type(String::new()))?;
    Ok(Value::str(&tag))
}
pub static TAG: Op = Op::function("slim_pr2.mathml.tag", "sympy_bela._runtime.slim_pr2_mathml_tag", &[pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Any, mathml_tag).borrow_objects();

fn pretty(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sympify = c.host.module_value("sympy_bela.sympy", "sympify", Value::Builtin("sympify"))?;
    let expression = c.call_value(&sympify, vec![a.value(1)])?;
    let xml = print(c, &a.value(0), &expression)?;
    Ok(Value::str(&xml.to_pretty_xml("\t", "\n")))
}
fn split(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(1), "name")?;
    let settings = resolve_settings(c, &attr::get(c, &a.value(0), "_settings")?)?;
    let (base, supers, subs) = if settings.disable_split_super_sub {
        (name, Vec::new(), Vec::new())
    } else { bela_printing::conventions::split_super_sub(&name) };
    Ok(Value::Tuple(vec![Value::str(&base), Value::List(supers.iter().map(|text| Value::str(text)).collect()), Value::List(subs.iter().map(|text| Value::str(text)).collect())]))
}
fn separated(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let separator = c.string(&a.value(2), "sep")?;
    let mut children = Vec::new();
    for item in iter::items(c, &a.value(1))? { children.push(print(c, &a.value(0), &item)?); }
    let row = layout::separated_by("(", ")", &separator, children);
    let dom = attr::get(c, &a.value(0), "dom")?;
    build(c, &dom, &row)
}
pub static PRETTY: Op = Op::function("slim_pr2.mathml.pretty", "sympy_bela._runtime.slim_pr2_mathml_pretty", &[pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Any, pretty).borrow_objects();
pub static SPLIT: Op = Op::function("slim_pr2.mathml.split", "sympy_bela._runtime.slim_pr2_mathml_split", &[pos("printer", Ty::Any), pos("name", Ty::Any)], Ty::Any, split).borrow_objects();
pub static SEPARATED: Op = Op::function("slim_pr2.mathml.separated", "sympy_bela._runtime.slim_pr2_mathml_separated", &[pos("printer", Ty::Any), pos("args", Ty::Any), pos("sep", Ty::Any)], Ty::Any, separated).borrow_objects();

fn build(c: &Ctx<'_>, dom: &Value, xml: &Xml) -> Result<Value> {
    match xml {
        Xml::Text { data, escaped: false } => attr::call(c, dom, "createTextNode", vec![Value::str(data)]),
        Xml::Text { data, escaped: true } => {
            let class = c.host.class_of(dom)?;
            let create = attr::get(c, &class, "createTextNode")?;
            c.call_value(&create, vec![dom.clone(), Value::str(data)])
        }
        Xml::Element(element) => {
            let node = attr::call(c, dom, "createElement", vec![Value::str(&element.tag)])?;
            for (key, value) in &element.attrs { attr::call(c, &node, "setAttribute", vec![Value::str(key), Value::str(value)])?; }
            for child in &element.children {
                let child = build(c, dom, child)?;
                attr::call(c, &node, "appendChild", vec![child])?;
            }
            Ok(node)
        }
    }
}
fn parenthesize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let printer = a.value(0);
    let item = a.value(1);
    let level = a.value(2);
    let strict = c.host.strict_bool(&a.value(3), "strict")?;
    let op = &super::printing_metadata_tier3::PRECEDENCE_TRADITIONAL;
    let args = crate::bind(op, vec![item.clone()], Vec::<(String, Value)>::new())?;
    let prec = op.run(c, &args)?;
    let wrap = c.host.compare("<", &prec, &level)? || (!strict && c.host.compare("<=", &prec, &level)?);
    let printed = attr::call(c, &printer, "_print", vec![item])?;
    if !wrap { return Ok(printed); }
    let row = Xml::el("mrow").with(Xml::leaf("mo", "(")).with(from_dom(c, &printed)?).with(Xml::leaf("mo", ")"));
    let dom = attr::get(c, &printer, "dom")?;
    build(c, &dom, &row)
}
pub static PAREN: Op = Op::function("slim_pr2.mathml.parenthesize", "sympy_bela._runtime.slim_pr2_mathml_parenthesize", &[
    pos("printer", Ty::Any), pos("item", Ty::Any), pos("level", Ty::Any), crate::op::opt("strict", Ty::Any, crate::op::Lit::Bool(false)),
], Ty::Any, parenthesize).borrow_objects();
