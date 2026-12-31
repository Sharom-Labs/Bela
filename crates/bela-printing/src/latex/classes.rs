//! The SymPy classes bela implements as user classes ([`Node::Opaque`]),
//! by class name: `Quaternion`, `Lambda`, `Dict`, the category theory
//! classes and those of differential geometry. Any other class prints as
//! `_print_Basic`.

use crate::display::precedence::MUL;
use crate::expr::{Expr, Node};
use crate::order::sort_key;

use super::LatexPrinter;
use super::symbols::glue;

/// The user classes this module prints by name.
pub const CLASSES: &[&str] = &[
    "Quaternion",
    "Lambda",
    "IdentityFunction",
    "Dict",
    "AppliedPermutation",
    "Manifold",
    "Patch",
    "CoordSystem",
    "CovarDerivativeOp",
    "BaseScalarField",
    "BaseVectorField",
    "Differential",
    "TensorProduct",
    "WedgeProduct",
    "Morphism",
    "NamedMorphism",
    "IdentityMorphism",
    "CompositeMorphism",
    "Category",
    "Diagram",
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "AlgebraicNumber",
];

/// The name held by a `Str` (or a symbol).
pub(crate) fn str_name(e: &Expr) -> String {
    match e.node() {
        Node::Str(s) => s.to_string(),
        Node::Symbol(s) => s.name().to_string(),
        _ => crate::display::to_str(e),
    }
}

/// The class name of an opaque node.
pub(crate) fn class_of(e: &Expr) -> Option<&str> {
    match e.node() {
        Node::Opaque(c, _) => Some(c.name()),
        _ => None,
    }
}

/// The domain and codomain of a morphism.
pub(crate) fn morphism_ends(m: &Expr) -> Option<(Expr, Expr)> {
    let a = m.args();
    match class_of(m)? {
        "IdentityMorphism" => Some((a[0].clone(), a[0].clone())),
        "CompositeMorphism" => {
            let comps = a[0].args();
            Some((
                morphism_ends(comps.first()?)?.0,
                morphism_ends(comps.last()?)?.1,
            ))
        }
        _ if a.len() >= 2 => Some((a[0].clone(), a[1].clone())),
        _ => None,
    }
}

/// The name of a morphism (`morphism.name`).
pub(crate) fn morphism_name(m: &Expr) -> String {
    match class_of(m) {
        Some("IdentityMorphism") => "id".into(),
        _ => m.args().get(2).map(str_name).unwrap_or_default(),
    }
}

impl LatexPrinter<'_> {
    /// `_print(Symbol(name))`.
    fn print_symbol_named(&mut self, e: &Expr, name: &str) -> String {
        let s = e.context().symbol(name);
        self.print(&s)
    }

    /// `_print_Dict` / `_print_dict` of `(key, value)` pairs.
    pub(super) fn print_dict_pairs(&mut self, pairs: &[Expr]) -> String {
        let mut pairs = pairs.to_vec();
        crate::order::sort_by_key(&mut pairs, |p| sort_key(&p.args()[0]));
        let items: Vec<String> = pairs
            .iter()
            .map(|p| {
                format!(
                    "{} : {}",
                    self.print(&p.args()[0]),
                    self.print(&p.args()[1])
                )
            })
            .collect();
        format!("\\left\\{{ {}\\right\\}}", items.join(", \\  "))
    }

    /// `_print_Morphism`: `domain\rightarrow codomain`.
    fn print_morphism(&mut self, m: &Expr) -> String {
        match morphism_ends(m) {
            Some((d, c)) => format!("{}\\rightarrow {}", self.print(&d), self.print(&c)),
            None => self.print_basic(m),
        }
    }

    /// The name of the coordinate of a base field, `coord_sys.symbols[index]`.
    fn coordinate_name(&mut self, field: &Expr) -> Option<String> {
        let [cs, index] = field.args() else {
            return None;
        };
        let i = index.as_number()?.as_integer()?.to_i64()? as usize;
        Some(str_name(cs.args().get(2)?.args().get(i)?))
    }

    /// A user class by its (or a base class's) name.
    pub fn print_class(&mut self, e: &Expr, name: &str, exp: Option<&str>) -> String {
        let _ = exp;
        let a = e.args().to_vec();
        match name {
            "Quaternion" => {
                let s: Vec<String> = a.iter().map(|x| self.parenthesize_strict(x, MUL)).collect();
                let mut parts = vec![s[0].clone()];
                for (t, u) in s[1..].iter().zip(["i", "j", "k"]) {
                    parts.push(format!("{t} {u}"));
                }
                parts.join(" + ")
            }
            "Lambda" => {
                let sig = a[0].args().to_vec();
                let symbols = if sig.len() == 1 {
                    self.print(&sig[0])
                } else {
                    self.print_tuple_items(&sig)
                };
                format!("\\left( {symbols} \\mapsto {} \\right)", self.print(&a[1]))
            }
            "IdentityFunction" => r"\left( x \mapsto x \right)".into(),
            "Dict" => self.print_dict_pairs(&a),
            "AppliedPermutation" => {
                format!("\\sigma_{{{}}}({})", self.print(&a[0]), self.print(&a[1]))
            }
            "Manifold" => {
                let (n, supers, subs) =
                    super::symbols::split_name(&str_name(&a[0]), self.s.disable_split_super_sub);
                glue(format!("\\text{{{n}}}"), &supers, &subs)
            }
            "Patch" => format!("\\text{{{}}}_{{{}}}", self.print(&a[0]), self.print(&a[1])),
            "CoordSystem" => {
                let patch = &a[1];
                format!(
                    "\\text{{{}}}^{{\\text{{{}}}}}_{{{}}}",
                    self.print(&a[0]),
                    self.print(&patch.args()[0]),
                    self.print(&patch.args()[1])
                )
            }
            "CovarDerivativeOp" => format!("\\mathbb{{\\nabla}}_{{{}}}", self.print(&a[0])),
            "BaseScalarField" | "BaseVectorField" => {
                let Some(n) = self.coordinate_name(e) else {
                    return self.print_basic(e);
                };
                let s = self.print_symbol_named(e, &n);
                if name == "BaseScalarField" {
                    format!("\\mathbf{{{s}}}")
                } else {
                    format!("\\partial_{{{s}}}")
                }
            }
            "Differential" => {
                let field = &a[0];
                let coord = matches!(class_of(field), Some("BaseScalarField" | "BaseVectorField"))
                    .then(|| self.coordinate_name(field))
                    .flatten();
                match coord {
                    Some(n) => format!("\\operatorname{{d}}{}", self.print_symbol_named(e, &n)),
                    None => format!("\\operatorname{{d}}\\left({}\\right)", self.print(field)),
                }
            }
            "TensorProduct" | "WedgeProduct" => {
                let op = if name == "TensorProduct" {
                    r" \otimes "
                } else {
                    r" \wedge "
                };
                let parts: Vec<String> = a.iter().map(|x| self.print(x)).collect();
                parts.join(op)
            }
            "Morphism" => self.print_morphism(e),
            "NamedMorphism" | "IdentityMorphism" => {
                let n = self.print_symbol_named(e, &morphism_name(e));
                format!("{n}:{}", self.print_morphism(e))
            }
            "CompositeMorphism" => {
                let comps = a[0].args().to_vec();
                let mut names: Vec<String> = comps
                    .iter()
                    .map(|m| self.print_symbol_named(e, &morphism_name(m)))
                    .collect();
                names.reverse();
                format!("{}:{}", names.join("\\circ "), self.print_morphism(e))
            }
            "Category" => {
                let n = self.print_symbol_named(e, &str_name(&a[0]));
                format!("\\mathbf{{{n}}}")
            }
            "Diagram" => {
                let empty = |d: &Expr| d.args().is_empty();
                if empty(&a[0]) {
                    let c = e.context();
                    return self.print(&c.empty_set());
                }
                let mut s = self.print(&a[0]);
                if !empty(&a[1]) {
                    s += &format!("\\Longrightarrow {}", self.print(&a[1]));
                }
                s
            }
            "AlgebraicNumber" => match crate::display::algebraic::algebraic_number_value(e) {
                Some(v) => self.print(&v),
                None => self.print_basic(e),
            },
            n if super::arrays::NDIM_CLASSES.contains(&n) => match self.print_ndim_array(e) {
                Some(s) => s,
                None => self.print_basic(e),
            },
            _ => self.print_basic(e),
        }
    }
}
