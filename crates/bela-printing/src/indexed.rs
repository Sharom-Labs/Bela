//! The LaTeX and pretty layouts of the indexed objects (`bela_core::indexed`).
//! Indexed-only formatting, using each surrounding printer recursively.
use crate::Expr;
use crate::pretty::stringpict::Pict;
use bela_core::indexed::{Kind, kind};
pub fn latex(e: &Expr, mut print: impl FnMut(&Expr) -> String) -> Option<String> {
    match kind(e)? {
        Kind::Idx => Some(if e.args().len() > 1 {
            format!(
                "{{{}}}_{{{}\\mathrel{{..}}\\nobreak {}}}",
                print(&e.args()[0]),
                print(&e.args()[1].args()[0]),
                print(&e.args()[1].args()[1])
            )
        } else {
            print(&e.args()[0])
        }),
        Kind::Base => Some(print(&e.args()[0])),
        Kind::Indexed => Some(format!(
            "{{{}}}_{{{}}}",
            print(&e.args()[0]),
            e.args()[1..]
                .iter()
                .map(&mut print)
                .collect::<Vec<_>>()
                .join(",")
        )),
    }
}
/// SymPy's pretty printer has no method for `Idx`, `IndexedBase` or
/// `Indexed`: `emptyPrinter` draws their `str`.
pub fn pretty(e: &Expr, _print: impl FnMut(&Expr) -> Pict) -> Option<Pict> {
    kind(e)?;
    Some(Pict::atom(&crate::display::to_str(e)))
}
