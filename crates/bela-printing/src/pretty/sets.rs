//! Sets: the number sets, intervals, finite sets, ranges, the set
//! operations, `Contains` and `ConditionSet`.
use bela_sets::prelude::FancysetsComplexRegionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::expr::{Compound, Expr, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sort_key;

use super::stringpict::{Part, Pict, next};
use super::symbology::{atom, pretty_atom};
use super::{Obj, PrettyError, PrettyPrinter};

/// Whether `e` is a set of one of the kinds `kinds`.
fn is_kind(e: &Expr, kinds: &[Compound]) -> bool {
    matches!(e.node(), Node::Compound(k, _) if kinds.contains(k))
}

/// The integer value of `e`.
fn int_of(e: &Expr) -> Option<Integer> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i.clone()),
        _ => None,
    }
}

/// Whether `e` is `oo` or `-oo`.
fn is_infinite(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(Special::Infinity | Special::NegativeInfinity)
    )
}

impl PrettyPrinter<'_> {
    /// A set by its kind; None for a kind drawn as `str`.
    pub(super) fn print_set(&mut self, e: &Expr, k: Compound, a: &[Expr]) -> Option<Pict> {
        use Compound::*;
        let u = self.unicode;
        Some(match k {
            EmptySet | Naturals | Naturals0 | Integers | Rationals | Complexes => {
                match pretty_atom(k.name(), None, false) {
                    Some(s) => Pict::atom(&s),
                    None => self.empty(e),
                }
            }
            Reals if u => Pict::atom(&atom("Reals")),
            Reals => {
                let items = [Obj::from("-oo"), Obj::from("oo")];
                self.seq(&items, Some("("), Some(")"))
            }
            UniversalSet if u => Pict::atom(&atom("Universe")),
            UniversalSet => Pict::atom("UniversalSet"),
            Interval => {
                if a[0] == a[1] {
                    return Some(self.seq_exprs(&a[..1], Some("{"), Some("}")));
                }
                let open = |x: &Expr| matches!(x.node(), Node::Special(Special::True));
                let l = if open(&a[2]) { "(" } else { "[" };
                let r = if open(&a[3]) { ")" } else { "]" };
                self.seq_exprs(&a[..2], Some(l), Some(r))
            }
            FiniteSet => {
                let mut items = a.to_vec();
                crate::order::sort_by_key(&mut items, sort_key);
                self.seq_exprs(&items, Some("{"), Some("}"))
            }
            Union => {
                let d = format!(
                    " {} ",
                    pretty_atom("Union", Some("U"), false).unwrap_or_default()
                );
                self.seq_joined(a, &d, &|s| {
                    is_kind(s, &[ProductSet, Intersection, Complement])
                })
            }
            Intersection => {
                let d = format!(
                    " {} ",
                    pretty_atom("Intersection", Some("n"), false).unwrap_or_default()
                );
                self.seq_joined(a, &d, &|s| is_kind(s, &[ProductSet, Union, Complement]))
            }
            Complement => self.seq_joined(a, r" \ ", &|s| {
                is_kind(s, &[ProductSet, Intersection, Union])
            }),
            SymmetricDifference => {
                if !u {
                    self.fail(PrettyError::NotImplemented(
                        "ASCII pretty printing of SymmetricDifference is not implemented".into(),
                    ));
                    return Some(Pict::atom(""));
                }
                let d = format!(" {} ", atom("SymmetricDifference"));
                self.seq_joined(a, &d, &|_| false)
            }
            ProductSet => {
                if !a.is_empty() && a.iter().all(|s| *s == a[0]) {
                    let base = self.print(&a[0]);
                    return Some(base.pow(&Pict::atom(&a.len().to_string())));
                }
                let ch = if u {
                    atom("Multiplication")
                } else {
                    "x".into()
                };
                let d = format!(" {ch} ");
                self.seq_joined(a, &d, &|s| is_kind(s, &[Union, Intersection, ProductSet]))
            }
            Range => return self.print_range(a),
            ConditionSet => self.print_condition_set(a),
            ImageSet => return self.print_image_set(a),
            CartesianComplexRegion | PolarComplexRegion => return self.print_complex_region(e, a),
            _ => return None,
        })
    }

    /// The `in` of the set builders.
    fn element_of(&self) -> String {
        if self.unicode {
            atom("SmallElementOf")
        } else {
            "in".into()
        }
    }

    /// `_print_ImageSet`: `{f(x) | x in S}`.
    fn print_image_set(&mut self, a: &[Expr]) -> Option<Pict> {
        let inn = self.element_of();
        let (sig, expr) = a[0].context().lambda_parts(&a[0]).ok()?;
        let sets = &a[1..];
        let expr = self.print(&expr);
        let sig = sig.args();
        let s = if sig.len() == 1 {
            let items = [Obj::from(&sig[0]), Obj::Str(inn), Obj::from(&sets[0])];
            self.seq_with(&items, None, None, " ", &|_| false, true)
        } else {
            let mut items = Vec::new();
            for (var, set) in sig.iter().zip(sets) {
                items.extend([
                    Obj::from(var),
                    Obj::from(" "),
                    Obj::Str(inn.clone()),
                    Obj::from(" "),
                    Obj::from(set),
                    Obj::from(", "),
                ]);
            }
            items.pop();
            self.seq_with(&items, None, None, "", &|_| false, true)
        };
        Some(self.vseparator(expr, s, Some("{"), Some("}"), " ", true))
    }

    /// `_print_ComplexRegion`: `{x + y*I | x, y in A x B}`.
    fn print_complex_region(&mut self, e: &Expr, a: &[Expr]) -> Option<Pict> {
        let inn = self.element_of();
        let c = e.context();
        let vars = c.complex_region_variables(e).ok()?;
        let vars = self.seq_exprs(&vars, None, None);
        let expr = self.print(&c.complex_region_expr(e).ok()?);
        let sets = self.print(&a[0]);
        let items = [Obj::Pict(vars), Obj::Str(inn), Obj::Pict(sets)];
        let cs = self.seq_with(&items, None, None, " ", &|_| false, true);
        Some(self.vseparator(expr, cs, Some("{"), Some("}"), " ", true))
    }

    /// `_print_Range`: the first elements, the last, and dots for the
    /// rest.
    fn print_range(&mut self, a: &[Expr]) -> Option<Pict> {
        let dots = if self.unicode {
            atom("Dots")
        } else {
            "...".into()
        };
        let c = a[0].context();
        let (start, stop, step) = (&a[0], &a[1], &a[2]);
        let num = |i: Integer| Obj::Expr(c.number(Number::Integer(i)));
        let dot = || Obj::Str(dots.clone());
        // `start + k*step`, the k-th element (symbolic bounds too).
        let at = |k: i64| -> Option<Obj> {
            let k = c.integer(k);
            let term = c.mul([k, step.clone()]).ok()?;
            Some(Obj::Expr(c.add([start.clone(), term]).ok()?))
        };
        let items: Vec<Obj> = if is_infinite(start) && is_infinite(stop) {
            let s = if int_of(step)?.is_negative() { -1 } else { 1 };
            vec![
                dot(),
                num(Integer::Small(-s)),
                num(Integer::ZERO),
                num(Integer::Small(s)),
                dot(),
            ]
        } else if is_infinite(start) {
            let last = c.sub(stop, step).ok()?;
            let before = c.sub(&last, step).ok()?;
            vec![dot(), Obj::Expr(before), Obj::Expr(last)]
        } else if is_infinite(stop) {
            vec![at(0)?, at(1)?, dot()]
        } else {
            let span = c.sub(stop, start).ok()?;
            let len = int_of(&c.div(&span, step).ok()?)?.to_i64()?.max(0);
            if len > 4 {
                vec![at(0)?, at(1)?, dot(), at(len - 1)?]
            } else {
                (0..len).map(at).collect::<Option<Vec<_>>>()?
            }
        };
        Some(self.seq(&items, Some("{"), Some("}")))
    }

    /// `_print_ConditionSet`: `{x | x in base and condition}`.
    fn print_condition_set(&mut self, a: &[Expr]) -> Pict {
        let (inn, and) = if self.unicode {
            (atom("SmallElementOf"), atom("And"))
        } else {
            ("in".into(), "and".into())
        };
        let vars = self.seq_exprs(std::slice::from_ref(&a[0]), None, None);
        let mut cond = self.print(&a[1]);
        if self.unicode {
            cond = Pict::laid_atom(cond.parens());
        }
        if matches!(a[2].node(), Node::Compound(Compound::UniversalSet, _)) {
            return self.vseparator(vars, cond, Some("{"), Some("}"), " ", true);
        }
        let base = self.print(&a[2]);
        let items = [
            Obj::Pict(vars.clone()),
            Obj::Str(inn),
            Obj::Pict(base),
            Obj::Str(and),
            Obj::Pict(cond),
        ];
        let cs = self.seq_with(&items, None, None, " ", &|_| false, true);
        self.vseparator(vars, cs, Some("{"), Some("}"), " ", true)
    }

    /// `_print_Contains`: `x ∈ S`, or `str` in ASCII.
    pub(super) fn print_contains(&mut self, e: &Expr, a: &[Expr]) -> Pict {
        if !self.unicode {
            return self.empty(e);
        }
        let el = format!(" {} ", atom("ElementOf"));
        let (v, s) = (self.print(&a[0]), self.print(&a[1]));
        Pict::laid_form(next(&[Part::Pict(&v), Part::Str(&el), Part::Pict(&s)]), 8)
    }
}
