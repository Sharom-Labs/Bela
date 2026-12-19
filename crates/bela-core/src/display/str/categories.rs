//! `str` of the category classes that print without a frontend class
//! (`NamedMorphism`, `Diagram`): the opaque nodes of `sympy.categories`
//! when no binding registered their Python classes.

use crate::{Expr, Node};

/// The built-in category forms without a frontend class registry. User
/// printing hooks take precedence in the caller; child values use that same
/// printer, including its ordering and settings.
pub fn native_str(e: &Expr, print: &mut impl FnMut(&Expr) -> String) -> Option<String> {
    let Node::Opaque(class, args) = e.node() else {
        return None;
    };
    match (class.name(), args.as_ref()) {
        ("NamedMorphism", [domain, codomain, name]) => {
            let Node::Str(name) = name.node() else {
                return None;
            };
            Some(format!(
                "NamedMorphism({}, {}, \"{}\")",
                print(domain),
                print(codomain),
                name
            ))
        }
        ("Diagram", [premises, conclusions, objects]) => {
            let premises = diagram_dict(premises, print)?;
            let conclusions = diagram_dict(conclusions, print)?;
            Some(format!(
                "Diagram({premises}, {conclusions}, {})",
                print(objects)
            ))
        }
        _ => None,
    }
}

fn diagram_dict(e: &Expr, print: &mut impl FnMut(&Expr) -> String) -> Option<String> {
    let Node::Opaque(class, pairs) = e.node() else {
        return None;
    };
    if class.name() != "Dict" {
        return None;
    }
    let mut pairs = pairs
        .iter()
        .map(|pair| match pair.args() {
            [key, value] => Some((key, value)),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    pairs.sort_by_cached_key(|(key, _)| crate::order::sort_key(key));
    let fields = pairs
        .into_iter()
        .map(|(key, value)| format!("{}: {}", print(key), print(value)))
        .collect::<Vec<_>>();
    Some(format!("{{{}}}", fields.join(", ")))
}
