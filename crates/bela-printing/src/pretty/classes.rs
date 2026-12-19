//! The SymPy classes bela implements as user classes ([`Node::Opaque`]),
//! by class name: `Lambda`, `Dict`, the category theory classes and those
//! of differential geometry. Any other class is drawn as `str`.

use crate::display::precedence::MUL;
use crate::display::precedence::precedence_traditional;
use crate::expr::{Expr, Node};
use crate::latex::classes::{class_of, morphism_ends, morphism_name, str_name};

use super::PrettyPrinter;
use super::stringpict::{Part, Pict, next};
use super::symbology::{atom, pretty_symbol, xs};

/// The user classes this module draws by name.
pub const CLASSES: &[&str] = &[
    "Lambda",
    "IdentityFunction",
    "Dict",
    "Manifold",
    "Patch",
    "CoordSystem",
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

/// The name of the coordinate of a base field, `coord_sys.symbols[index]`.
fn coordinate_name(field: &Expr) -> Option<String> {
    let [cs, index] = field.args() else {
        return None;
    };
    let i = index.as_number()?.as_integer()?.to_i64()? as usize;
    Some(str_name(cs.args().get(2)?.args().get(i)?))
}

impl PrettyPrinter<'_> {
    /// `_print_Morphism`: `domain ——▶ codomain` (one line high).
    fn print_morphism(&mut self, m: &Expr) -> Pict {
        let Some((d, c)) = morphism_ends(m) else {
            return self.empty(m);
        };
        let (pd, pc) = (self.print(&d), self.print(&c));
        let tail = pd.right(&[Part::Str(xs("-->")), Part::Pict(&pc)]).0;
        Pict::atom(&tail)
    }

    /// `_print_NamedMorphism` of a morphism named `name`.
    fn print_named_morphism(&mut self, m: &Expr, name: &str) -> Pict {
        let pn = Pict::atom(&pretty_symbol(name, false));
        let pm = self.print_morphism(m);
        Pict::atom(&pn.right(&[Part::Str(":"), Part::Pict(&pm)]).0)
    }

    /// A user class by its (or a base class's) name.
    pub fn print_class(&mut self, e: &Expr, name: &str) -> Pict {
        let a = e.args().to_vec();
        match name {
            "Lambda" => {
                let sig = a[0].args().to_vec();
                let var = if sig.len() == 1 && matches!(sig[0].node(), Node::Symbol(_)) {
                    self.print(&sig[0])
                } else {
                    self.print(&a[0])
                };
                let arrow = if self.unicode {
                    format!(" {} ", atom("ArrowFromBar"))
                } else {
                    " -> ".into()
                };
                let body = self.print(&a[1]);
                Pict::laid_form(
                    next(&[Part::Pict(&var), Part::Str(&arrow), Part::Pict(&body)]),
                    8,
                )
            }
            "IdentityFunction" => {
                let x = self.print_symbol_named("x");
                let arrow = if self.unicode {
                    format!(" {} ", atom("ArrowFromBar"))
                } else {
                    " -> ".into()
                };
                Pict::laid_form(
                    next(&[Part::Pict(&x), Part::Str(&arrow), Part::Pict(&x)]),
                    8,
                )
            }
            "Dict" => self.print_dict_pairs(&a),
            "Manifold" | "Patch" | "CoordSystem" => Pict::atom(&str_name(&a[0])),
            "BaseScalarField" => match coordinate_name(e) {
                Some(n) => Pict::atom(&pretty_symbol(&n, false)),
                None => self.empty(e),
            },
            "BaseVectorField" => match coordinate_name(e) {
                Some(n) => Pict::atom(&pretty_symbol(&format!("\u{2202}_{n}"), false)),
                None => self.empty(e),
            },
            "Differential" => {
                let d = if self.unicode {
                    atom("Differential")
                } else {
                    "d".into()
                };
                let field = &a[0];
                let coord = matches!(class_of(field), Some("BaseScalarField" | "BaseVectorField"))
                    .then(|| coordinate_name(field))
                    .flatten();
                match coord {
                    Some(n) => Pict::atom(&format!("{d} {}", pretty_symbol(&n, false))),
                    None => {
                        let p = Pict::laid_atom(self.print(field).parens());
                        Pict::laid_atom(p.left1(d.as_str()))
                    }
                }
            }
            "TensorProduct" | "WedgeProduct" => {
                let op = match (name, self.unicode) {
                    ("TensorProduct", true) => "\u{2297}",
                    ("TensorProduct", false) => ".*",
                    (_, true) => "\u{2227}",
                    (_, false) => "/\\",
                };
                self.seq_joined(&a, op, &|x| precedence_traditional(x) <= MUL)
            }
            "Morphism" => self.print_morphism(e),
            "NamedMorphism" | "IdentityMorphism" => {
                let n = morphism_name(e);
                self.print_named_morphism(e, &n)
            }
            "CompositeMorphism" => {
                let mut names: Vec<String> = a[0]
                    .args()
                    .iter()
                    .map(|m| pretty_symbol(&morphism_name(m), false))
                    .collect();
                names.reverse();
                let pn = Pict::atom(&format!("{}:", names.join(xs("."))));
                let pm = self.print_morphism(e);
                Pict::atom(&pn.right1(&pm).0)
            }
            "Category" => Pict::atom(&pretty_symbol(&str_name(&a[0]), false)),
            "Diagram" => {
                if a[0].args().is_empty() {
                    let c = e.context();
                    return self.print(&c.empty_set());
                }
                let premises = self.print(&a[0]);
                if a[1].args().is_empty() {
                    return Pict::atom(&premises.picture[0]);
                }
                let arrow = format!(" {} ", xs("==>"));
                let conclusions = self.print(&a[1]).picture[0].clone();
                let r = premises.right(&[Part::Str(&arrow), Part::Str(&conclusions)]);
                Pict::atom(&r.0)
            }
            "AlgebraicNumber" => match crate::display::algebraic::algebraic_number_value(e) {
                Some(v) => self.print(&v),
                None => self.empty(e),
            },
            n if crate::latex::arrays::NDIM_CLASSES.contains(&n) => {
                match self.print_ndim_array(e) {
                    Some(p) => p,
                    None => self.empty(e),
                }
            }
            _ => self.empty(e),
        }
    }
}
