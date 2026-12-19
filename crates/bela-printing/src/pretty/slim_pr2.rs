//! Checked layout helpers shared by the printer adapters.
use super::stringpict::Laid;
use super::{Part, Pict, stringpict};
use bela_core::{Error, Result};

pub enum Arg {
    Pict(Pict),
    Str(String),
}
fn parts(args: &[Arg], line: bool) -> Vec<Part<'_>> {
    args.iter()
        .map(|arg| match arg {
            Arg::Pict(p) => Part::Pict(p),
            Arg::Str(s) if line && s == "line" => Part::Line,
            Arg::Str(s) => Part::Str(s),
        })
        .collect()
}
pub fn next(args: &[Arg]) -> Result<Laid> {
    if args.is_empty() {
        return Err(Error::InvalidArgument(
            "max() iterable argument is empty".into(),
        ));
    }
    Ok(stringpict::next(&parts(args, false)))
}
pub fn stack(args: &[Arg]) -> Result<Laid> {
    let width = args
        .iter()
        .map(|arg| match arg {
            Arg::Pict(p) => p.width(),
            Arg::Str(s) if s == "line" => -1,
            Arg::Str(s) => Pict::new(s, 0).width(),
        })
        .max()
        .unwrap_or(-1);
    if width <= 0 {
        return Err(Error::InvalidArgument(
            "Length should be greater than 0".into(),
        ));
    }
    Ok(stringpict::stack(&parts(args, true)))
}
pub fn function_application(f: Pict, arguments: Pict, left: &str, right: &str) -> Pict {
    let a = Pict::laid_atom(
        arguments
            .parens_with(Some(left), Some(right), false)
            .unwrap_or_else(|| arguments.parens()),
    );
    let mut p = Pict::laid_form(f.right1(&a), super::binding::FUNC);
    p.func = Some(Box::new((f, a)));
    p
}
pub fn parens(p: &Pict, left: Option<&str>, right: Option<&str>, nougly: bool) -> Result<Laid> {
    p.parens_with(left, right, nougly)
        .ok_or_else(|| Error::Key(format!("{left:?} or {right:?}")))
}
pub fn broken_root() -> Error {
    Error::Attribute("'tuple' object has no attribute 'baseline'".into())
}

pub fn apply(function: &str, forms: &[Pict]) -> Result<Pict> {
    use super::binding::{ATOM, DIV, FUNC};
    if ["sin", "cos", "tan"].contains(&function) {
        if forms.len() != 1 {
            return Err(Error::Assertion(format!(
                "Simple function {function} must have 1 argument"
            )));
        }
        if forms[0].bind() <= DIV {
            return Ok(Pict::laid_form(
                forms[0].left1(format!("{function} ").as_str()),
                FUNC,
            ));
        }
    }
    let mut parts = Vec::new();
    for (index, form) in forms.iter().enumerate() {
        if index > 0 {
            parts.push(Part::Str(","));
        }
        parts.push(Part::Pict(form));
    }
    let list = Pict::laid(stringpict::next(&parts));
    let list = Pict::laid(list.parens());
    Ok(Pict::laid_form(list.left1(function), ATOM))
}

#[cfg(test)]
#[path = "slim_pr2/tests.rs"]
mod tests;

pub fn has_foreign_classes(e: &bela_core::Expr) -> bool {
    e.has_opaque() && bela_core::traverse::post_order(std::slice::from_ref(e)).iter().any(|node| {
        matches!(node.node(), bela_core::Node::Opaque(class, _) if !super::classes::CLASSES.contains(&class.name()))
    })
}
