//! The second-quantization classes' own `__str__`, `__repr__` and
//! `_latex` forms.
use super::{SqClass, fermi_level, sq_class};
use crate::display::to_str;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Result};

/// Python's `repr` of an expression, which SymPy's `Basic.__repr__`
/// makes its `str`.
fn py_repr(e: &Expr) -> String {
    to_str(e)
}

/// `repr` of a Python tuple of expressions.
fn tuple_repr(items: &[Expr]) -> String {
    match items {
        [one] => format!("({},)", py_repr(one)),
        _ => format!(
            "({})",
            items.iter().map(py_repr).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// The operator symbol (`op_symbol`) of an operator class.
fn op_symbol(k: SqClass) -> &'static str {
    match k {
        SqClass::AnnihilateBoson => "b",
        SqClass::CreateBoson => "b+",
        SqClass::AnnihilateFermion => "f",
        SqClass::CreateFermion => "f+",
        _ => "sq",
    }
}

fn brackets(k: SqClass) -> (&'static str, &'static str) {
    if k.is_ket() {
        ("|", ">")
    } else if k.is_bra() {
        ("<", "|")
    } else {
        ("", "")
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SecondquantTextContext {
    /// `str(e)` (`repr` false) or `repr(e)` where the class defines its
    /// own `__str__` or `__repr__`; `None` for the default printing.
    fn sq_text(&self, e: &Expr, repr: bool) -> Result<Option<String>>;
    /// `e._latex(printer)`, the parts printed by `print` (the printer's
    /// `_print`); `None` for a class without its own.
    fn sq_latex(&self, e: &Expr, print: &mut dyn FnMut(&Expr) -> String) -> Result<Option<String>>;
}

impl SecondquantTextContext for crate::Context {
    fn sq_text(&self, e: &Expr, repr: bool) -> Result<Option<String>> {
        let Some(k) = sq_class(e) else {
            return Ok(None);
        };
        let a = e.args();
        Ok(Some(match k {
            k if k.is_operator() => {
                if repr {
                    match k {
                        SqClass::AnnihilateBoson
                        | SqClass::CreateBoson
                        | SqClass::AnnihilateFermion
                        | SqClass::CreateFermion => format!("{}({})", k.name(), to_str(&a[0])),
                        _ => return Ok(None),
                    }
                } else {
                    format!("{}({})", op_symbol(k), py_repr(&a[0]))
                }
            }
            k if k.is_state() => {
                let occ = a[0].args();
                if repr {
                    if k.is_fermion_state() {
                        let level = fermi_level(k);
                        if level != 0 {
                            format!("FockStateKet({}, fermi_level={level})", py_repr(&a[0]))
                        } else {
                            format!("FockStateKet({})", py_repr(&a[0]))
                        }
                    } else {
                        format!("FockState({})", py_repr(&a[0]))
                    }
                } else {
                    let (l, r) = brackets(k);
                    let labels = if k.is_fermion_state() {
                        tuple_repr(&self.sq_state_labels(e)?)
                    } else {
                        py_repr(&self.tuple_(occ.to_vec()))
                    };
                    format!("{l}{labels}{r}")
                }
            }
            SqClass::Commutator => {
                if repr {
                    format!("Commutator({},{})", to_str(&a[0]), to_str(&a[1]))
                } else {
                    format!("[{},{}]", to_str(&a[0]), to_str(&a[1]))
                }
            }
            SqClass::NO => {
                if repr {
                    format!("NO({})", to_str(&a[0]))
                } else {
                    format!(":{}:", to_str(&a[0]))
                }
            }
            SqClass::AntiSymmetricTensor if !repr => {
                format!("{}({},{})", to_str(&a[0]), to_str(&a[1]), to_str(&a[2]))
            }
            _ => return Ok(None),
        }))
    }
    fn sq_latex(&self, e: &Expr, print: &mut dyn FnMut(&Expr) -> String) -> Result<Option<String>> {
        let Some(k) = sq_class(e) else {
            return Ok(None);
        };
        let a = e.args();
        let state = |print: &mut dyn FnMut(&Expr) -> String| {
            if a[0].is_zero() {
                "0".to_string()
            } else {
                print(&a[0])
            }
        };
        Ok(Some(match k {
            SqClass::AnnihilateBoson => format!("b_{{{}}}", state(print)),
            SqClass::CreateBoson => format!("{{b^\\dagger_{{{}}}}}", state(print)),
            SqClass::AnnihilateFermion => format!("a_{{{}}}", state(print)),
            SqClass::CreateFermion => format!("{{a^\\dagger_{{{}}}}}", state(print)),
            k if k.is_state() => {
                let (l, r) = if k.is_ket() {
                    ("\\left|", "\\right\\rangle")
                } else if k.is_bra() {
                    ("\\left\\langle", "\\right|")
                } else {
                    ("", "")
                };
                let labels = self.tuple_(self.sq_state_labels(e)?);
                format!("{l}{}{r}", print(&labels))
            }
            SqClass::Commutator => {
                format!("\\left[{},{}\\right]", print(&a[0]), print(&a[1]))
            }
            SqClass::NO => format!("\\left\\{{{}\\right\\}}", print(&a[0])),
            SqClass::AntiSymmetricTensor => {
                let upper: String = a[1].args().iter().map(&mut *print).collect();
                let lower: String = a[2].args().iter().map(&mut *print).collect();
                format!("{{{}^{{{upper}}}_{{{lower}}}}}", to_str(&a[0]))
            }
            SqClass::PermutationOperator => format!("P({}{})", print(&a[0]), print(&a[1])),
            _ => return Ok(None),
        }))
    }
}
