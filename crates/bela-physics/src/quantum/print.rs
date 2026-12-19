//! The quantum classes' own printing: `_sympystr`, `_sympyrepr`, `_latex`
//! and `_pretty` (with `_print_contents`, `_print_label` and the state
//! brackets), as `qexpr.py` and the class modules define them.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{QInfo, QRole, info};
use crate::{Context, Expr, Node};
use bela_printing::pretty::Part;
use bela_printing::pretty::Pict;
use bela_printing::pretty::binding;
use bela_printing::pretty::stringpict::next;

/// The printer of the parts (`printer._print`).
pub type Print<'a> = &'a mut dyn FnMut(&Expr) -> String;

pub(crate) fn label(e: &Expr) -> Vec<Expr> {
    Context::global()
        .q_label(e)
        .unwrap_or_else(|_| e.args().to_vec())
}

fn separator(i: &QInfo) -> &'static str {
    if i.is(QRole::Operator) || i.is(QRole::SpinState) {
        ","
    } else {
        ""
    }
}

pub(crate) fn join(items: &[Expr], sep: &str, p: Print<'_>) -> String {
    items.iter().map(p).collect::<Vec<_>>().join(sep)
}

/// The brackets of a state: `(lbracket, rbracket)`.
fn brackets(i: &QInfo) -> (&'static str, &'static str) {
    if i.is(QRole::KetBase) {
        ("|", ">")
    } else if i.is(QRole::BraBase) {
        ("<", "|")
    } else {
        ("", "")
    }
}

fn brackets_latex(i: &QInfo) -> (&'static str, &'static str) {
    if i.is(QRole::KetBase) {
        ("\\left|", "\\right\\rangle ")
    } else if i.is(QRole::BraBase) {
        ("\\left\\langle ", "\\right|")
    } else {
        ("", "")
    }
}

fn brackets_ucode(i: &QInfo) -> (&'static str, &'static str) {
    if i.is(QRole::KetBase) {
        ("\u{2758}", "\u{27e9}")
    } else if i.is(QRole::BraBase) {
        ("\u{27e8}", "\u{2758}")
    } else {
        ("", "")
    }
}

fn is_arith(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_))
}

fn is_add_mul(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_) | Node::Mul(_))
}

/// `_print_contents` (str or LaTeX).
fn contents(e: &Expr, i: &QInfo, latex: bool, p: Print<'_>) -> String {
    let l = label(e);
    if i.is(QRole::IntQubitState) {
        return int_label(e);
    }
    if let Some(r) = super::pauli::sigma_role(e) {
        let (name, sub) = super::pauli::sigma_names(r);
        return match (latex, super::pauli::use_name(e)) {
            (false, _) => format!("{name}()"),
            (true, true) => format!(
                "{{\\sigma_{sub}^{{({})}}}}",
                crate::display::to_str(&e.args()[0])
            ),
            (true, false) => format!("{{\\sigma_{sub}}}"),
        };
    }
    if i.is(QRole::TimeDepState) {
        let t = e.args().last().cloned();
        let time = t.map(|t| p(&t)).unwrap_or_default();
        return format!("{};{}", join(&l, separator(i), p), time);
    }
    if i.is(QRole::IdentityOperator) {
        return if latex {
            "{\\mathcal{I}}".into()
        } else {
            "I".into()
        };
    }
    if i.is(QRole::RaisingOp) {
        let a = p(&e.args()[0]);
        return if latex {
            format!("{a}^{{\\dagger}}")
        } else {
            format!("{}({a})", i.name())
        };
    }
    if i.is(QRole::FermionOp) || i.is(QRole::BosonOp) {
        let name = crate::display::to_str(&e.args()[0]);
        return match (latex, super::fermion::is_annihilation(e)) {
            (true, true) => format!("{{{name}}}"),
            (true, false) => format!("{{{{{name}}}^\\dagger}}"),
            (false, true) => name,
            (false, false) => format!("Dagger({name})"),
        };
    }
    if i.is(QRole::CoupledSpinState) {
        return coupled_label(e, latex, p);
    }
    if let Some(r) = super::spin::ops::spin_role(i) {
        let name = crate::display::to_str(&e.args()[0]);
        let coord = super::spin::ops::coord(r).unwrap();
        return match (latex, r) {
            (true, QRole::J2Op) => format!("{name}^2"),
            (true, _) => format!("{name}_{coord}"),
            (false, _) => format!("{name}{coord}"),
        };
    }
    if i.is(QRole::Operator) && l.len() != 1 {
        let name = match (i.is(QRole::Rotation), latex) {
            (true, true) => "\\mathcal{R}",
            (true, false) => "R",
            _ if latex && i.is(QRole::Density) => "\\rho",
            _ => i.name(),
        };
        return if latex {
            format!("{name}\\left({}\\right)", join(&l, ",", p))
        } else {
            format!("{name}({})", join(&l, ",", p))
        };
    }
    join(&l, separator(i), p)
}

/// The coupled spaces and their `j`s, but the last (`coupled_n[:-1]`,
/// sorted, and `coupled_jn[:-1]`).
fn coupled_parts(e: &Expr) -> Vec<(Vec<i64>, Expr)> {
    let Ok((n, jn)) = super::spin::coupled::coupled_of(e) else {
        return vec![];
    };
    let k = jn.len().saturating_sub(1);
    n.into_iter()
        .zip(jn)
        .take(k)
        .map(|((a, b), j)| {
            let mut s: Vec<i64> = a.into_iter().chain(b).collect();
            s.sort();
            (s, j)
        })
        .collect()
}

/// `CoupledSpinState._print_label` (str) or `_print_label_latex`.
fn coupled_label(e: &Expr, latex: bool, p: Print<'_>) -> String {
    let a = e.args();
    let mut label = vec![p(&a[0]), p(&a[1])];
    for (i, ji) in a[2].args().iter().enumerate() {
        let s = p(ji);
        label.push(if latex {
            format!("j_{{{}}}={s}", i + 1)
        } else {
            format!("j{}={s}", i + 1)
        });
    }
    for (n, j) in coupled_parts(e) {
        let n = n
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let s = p(&j);
        label.push(if latex {
            format!("j_{{{n}}}={s}")
        } else {
            format!("j({n})={s}")
        });
    }
    label.join(",")
}

/// `str(e)` (`repr` false) or `srepr(e)` of a quantum object, the parts
/// printed by `p`; `None` for one without a printer of its own.
pub fn text(e: &Expr, repr: bool, p: Print<'_>) -> Option<String> {
    let i = info(e)?;
    // An `Atom`, printed as one.
    if i.is(QRole::OracleGateFunction) {
        return None;
    }
    let a = e.args();
    let name = i.name();
    let r = match i.role() {
        _ if i.is(QRole::HilbertSpace) => return hilbert_text(e, &i, repr, p),
        _ if i.is(QRole::Tr) => {
            if repr {
                return None;
            }
            format!("Tr({})", p(&a[0]))
        }
        _ if i.is(QRole::OuterProduct) => {
            if repr {
                format!("{name}({},{})", p(&a[0]), p(&a[1]))
            } else {
                format!("{}{}", p(&a[0]), p(&a[1]))
            }
        }
        _ if i.is(QRole::InnerProduct) => {
            if repr {
                format!("{name}({},{})", p(&a[0]), p(&a[1]))
            } else {
                let sbra = p(&a[0]);
                let sket = p(&a[1]);
                let b: String = {
                    let mut c = sbra.chars();
                    c.next_back();
                    c.as_str().to_string()
                };
                let k: String = sket.chars().skip(1).collect();
                format!("{b}|{k}")
            }
        }
        _ if i.is(QRole::Commutator) => {
            if repr {
                format!("{name}({},{})", p(&a[0]), p(&a[1]))
            } else {
                format!("[{},{}]", p(&a[0]), p(&a[1]))
            }
        }
        _ if i.is(QRole::AntiCommutator) => {
            if repr {
                format!("{name}({},{})", p(&a[0]), p(&a[1]))
            } else {
                format!("{{{},{}}}", p(&a[0]), p(&a[1]))
            }
        }
        _ if i.is(QRole::TensorProduct) => {
            if repr {
                return None;
            }
            let parts: Vec<String> = a
                .iter()
                .map(|x| {
                    if is_arith(x) {
                        format!("({})", p(x))
                    } else {
                        p(x)
                    }
                })
                .collect();
            parts.join("x")
        }
        _ if i.is(QRole::Gate) && !repr => super::gate::print::gate_str(e, &i, p),
        _ if i.is(QRole::IntQubitState) && repr => format!("{name}({})", int_label(e)),
        _ if i.is(QRole::QExpr) => {
            if repr {
                let l = label(e);
                let mut s = join(&l, ",", p);
                if i.is(QRole::TimeDepState) {
                    let t = a.last().map(&mut *p).unwrap_or_default();
                    s = format!("{s},{t}");
                }
                format!("{name}({s})")
            } else {
                let c = contents(e, &i, false, p);
                let (l, r) = brackets(&i);
                format!("{l}{c}{r}")
            }
        }
        _ => return None,
    };
    Some(r)
}

fn hilbert_text(e: &Expr, i: &QInfo, repr: bool, p: Print<'_>) -> Option<String> {
    let a = e.args();
    let paren = |x: &Expr, s: String| {
        if super::registry::is(x, QRole::DirectSumHilbertSpace) {
            format!("({s})")
        } else {
            s
        }
    };
    Some(match i.role() {
        QRole::ComplexSpace => {
            if repr {
                format!("{}({})", i.name(), p(&a[0]))
            } else {
                format!("C({})", p(&a[0]))
            }
        }
        QRole::L2 => format!("L2({})", p(&a[0])),
        QRole::FockSpace => {
            if repr {
                "FockSpace()".into()
            } else {
                "F".into()
            }
        }
        QRole::TensorProductHilbertSpace => {
            let parts: Vec<String> = a
                .iter()
                .map(|x| {
                    let s = p(x);
                    paren(x, s)
                })
                .collect();
            if repr {
                format!("TensorProductHilbertSpace({})", parts.join(","))
            } else {
                parts.join("*")
            }
        }
        QRole::DirectSumHilbertSpace => {
            let parts: Vec<String> = a.iter().map(&mut *p).collect();
            if repr {
                format!("DirectSumHilbertSpace({})", parts.join(","))
            } else {
                parts.join("+")
            }
        }
        QRole::TensorPowerHilbertSpace => {
            if repr {
                format!("TensorPowerHilbertSpace({},{})", p(&a[0]), p(&a[1]))
            } else {
                format!("{}**{}", p(&a[0]), p(&a[1]))
            }
        }
        _ => {
            if repr {
                format!("{}()", i.name())
            } else {
                "H".into()
            }
        }
    })
}

/// `latex(e)` of a quantum object.
pub fn latex(e: &Expr, p: Print<'_>) -> Option<String> {
    let i = info(e)?;
    // An `Atom`, printed as one.
    if i.is(QRole::OracleGateFunction) {
        return None;
    }
    let a = e.args();
    if super::cg::is_coefficient(&i) {
        return Some(super::cg::latex(e, &i, p));
    }
    if i.is(QRole::Tr) {
        return Some(format!(
            "\\operatorname{{tr}}\\left({}\\right)",
            p(&e.args()[0])
        ));
    }
    if i.is(QRole::WignerD) {
        return Some(super::spin::print::wigner_d_latex(e, p));
    }
    if i.is(QRole::HilbertSpace) {
        let wrap = |x: &Expr, s: String| {
            if super::registry::is(x, QRole::DirectSumHilbertSpace)
                || super::registry::is(x, QRole::TensorProductHilbertSpace)
            {
                format!("\\left({s}\\right)")
            } else {
                s
            }
        };
        return Some(match i.role() {
            QRole::ComplexSpace => format!("\\mathcal{{C}}^{{{}}}", p(&a[0])),
            QRole::L2 => format!("{{\\mathcal{{L}}^2}}\\left( {} \\right)", p(&a[0])),
            QRole::FockSpace => "\\mathcal{F}".into(),
            QRole::TensorProductHilbertSpace | QRole::DirectSumHilbertSpace => {
                let op = if i.role() == QRole::DirectSumHilbertSpace {
                    "\\oplus "
                } else {
                    "\\otimes "
                };
                a.iter()
                    .map(|x| {
                        let s = p(x);
                        wrap(x, s)
                    })
                    .collect::<Vec<_>>()
                    .join(op)
            }
            QRole::TensorPowerHilbertSpace => {
                format!("{{{}}}^{{\\otimes {}}}", p(&a[0]), p(&a[1]))
            }
            _ => "\\mathcal{H}".into(),
        });
    }
    if i.is(QRole::OuterProduct) {
        return Some(format!("{}{}", p(&a[0]), p(&a[1])));
    }
    if i.is(QRole::InnerProduct) {
        let bi = info(&a[0])?;
        let bra = contents(&a[0], &bi, true, p);
        return Some(format!("\\left\\langle {} \\right. {}", bra, p(&a[1])));
    }
    if i.is(QRole::Commutator) {
        return Some(format!("\\left[{},{}\\right]", p(&a[0]), p(&a[1])));
    }
    if i.is(QRole::AntiCommutator) {
        return Some(format!("\\left\\{{{},{}\\right\\}}", p(&a[0]), p(&a[1])));
    }
    if i.is(QRole::TensorProduct) {
        let n = a.len();
        let mut s = String::new();
        for (k, x) in a.iter().enumerate() {
            let wrap = is_add_mul(x);
            if wrap {
                s.push_str("\\left(");
            }
            s.push('{');
            s.push_str(&p(x));
            s.push('}');
            if wrap {
                s.push_str("\\right)");
            }
            if k != n - 1 {
                s.push_str("\\otimes ");
            }
        }
        return Some(s);
    }
    if i.is(QRole::Gate) {
        return Some(super::gate::print::gate_latex(e, &i, p));
    }
    if i.is(QRole::QExpr) {
        let c = contents(e, &i, true, p);
        if i.is(QRole::StateBase) {
            let (l, r) = brackets_latex(&i);
            return Some(format!("{{{l}{c}{r}}}"));
        }
        return Some(c);
    }
    None
}

pub(crate) fn rf(p: &Pict, parts: &[Part<'_>]) -> Pict {
    Pict::laid_form(p.right(parts), binding::ATOM)
}

fn lf(p: &Pict, parts: &[Part<'_>]) -> Pict {
    Pict::laid_form(p.left(parts), binding::ATOM)
}

pub(crate) fn parens(p: &Pict, l: &str, r: &str) -> Pict {
    Pict::laid_form(p.parens_of(l, r), binding::ATOM)
}

/// The pretty form of the parts.
pub type PrettyPrint<'a> = &'a mut dyn FnMut(&Expr) -> Pict;

/// `_print_sequence_pretty(seq, sep)`.
pub(crate) fn seq_pretty(items: &[Expr], sep: &str, p: PrettyPrint<'_>) -> Pict {
    let mut f = p(&items[0]);
    for x in &items[1..] {
        f = rf(&f, &[Part::Str(sep)]);
        let px = p(x);
        f = rf(&f, &[Part::Pict(&px)]);
    }
    f
}

/// `_print_contents_pretty`.
fn contents_pretty(e: &Expr, i: &QInfo, _unicode: bool, p: PrettyPrint<'_>) -> Pict {
    let l = label(e);
    if i.is(QRole::IntQubitState) {
        return Pict::atom(&int_label(e));
    }
    if i.is(QRole::TimeDepState) {
        let lab = seq_pretty(&l, separator(i), p);
        let time = p(e.args().last().unwrap());
        return Pict::laid_form(
            next(&[Part::Pict(&lab), Part::Str(";"), Part::Pict(&time)]),
            binding::ATOM,
        );
    }
    if i.is(QRole::IdentityOperator) {
        return Pict::atom("I");
    }
    if i.is(QRole::RaisingOp) {
        return p(&e.args()[0]).pow(&Pict::atom("\u{2020}"));
    }
    if i.is(QRole::FermionOp) || i.is(QRole::BosonOp) {
        let f = p(&e.args()[0]);
        return if super::fermion::is_annihilation(e) {
            f
        } else {
            f.pow(&Pict::atom("\u{2020}"))
        };
    }
    if i.is(QRole::CoupledSpinState) {
        return coupled_label_pretty(e, p);
    }
    if let Some(r) = super::spin::ops::spin_role(i) {
        let name = crate::display::to_str(&e.args()[0]);
        if r == QRole::J2Op {
            return Pict::atom(&name).pow(&Pict::atom("2"));
        }
        // `_print_subscript_pretty(a, b)`
        let a = Pict::new(&name, 0);
        let b = Pict::new(super::spin::ops::coord(r).unwrap(), 0);
        let top = Pict::laid_form(
            b.left(&[Part::Str(&" ".repeat(a.width() as usize))]),
            binding::ATOM,
        );
        let bot = Pict::laid_form(
            a.right(&[Part::Str(&" ".repeat(b.width() as usize))]),
            binding::ATOM,
        );
        return Pict::laid_form(bot.below(&[Part::Pict(&top)]), binding::POW);
    }
    if i.is(QRole::Operator) && l.len() != 1 {
        let name = if i.is(QRole::Rotation) {
            Pict::atom(if _unicode { "\u{211b} " } else { "R " })
        } else if i.is(QRole::Density) {
            Pict::atom("\u{3c1}")
        } else {
            Pict::atom(i.name())
        };
        let lab = parens(&seq_pretty(&l, ",", p), "(", ")");
        return rf(&name, &[Part::Pict(&lab)]);
    }
    seq_pretty(&l, separator(i), p)
}

/// `CoupledSpinState._print_label_pretty`.
fn coupled_label_pretty(e: &Expr, p: PrettyPrint<'_>) -> Pict {
    use bela_printing::pretty::symbology::pretty_symbol;
    let a = e.args();
    let mut label = vec![p(&a[0]), p(&a[1])];
    for (i, ji) in a[2].args().iter().enumerate() {
        let symb = pretty_symbol(&format!("j{}", i + 1), false);
        let pj = p(ji);
        label.push(rf(&Pict::new(&format!("{symb}="), 0), &[Part::Pict(&pj)]));
    }
    for (n, j) in coupled_parts(e) {
        let n = n
            .iter()
            .map(|i| {
                let s = pretty_symbol(&format!("j{i}"), false);
                s.chars().last().map(String::from).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(",");
        let pj = p(&j);
        label.push(rf(&Pict::new(&format!("j{n}="), 0), &[Part::Pict(&pj)]));
    }
    let mut f = label[0].clone();
    for x in &label[1..] {
        f = rf(&f, &[Part::Str(",")]);
        f = rf(&f, &[Part::Pict(x)]);
    }
    f
}

/// `_pretty_brackets(height)` of a state.
fn pretty_brackets(i: &QInfo, height: i64, unicode: bool) -> (Pict, Pict) {
    let (lb, rb) = if unicode {
        brackets_ucode(i)
    } else {
        brackets(i)
    };
    if height == 1 {
        return (Pict::new(lb, 0), Pict::new(rb, 0));
    }
    let (slash, bslash, vert) = if unicode {
        ("\u{2571}", "\u{2572}", "\u{2502}")
    } else {
        ("/", "\\", "|")
    };
    let height = (height + height % 2) as usize;
    let half = height / 2;
    let make = |b: &str| -> Pict {
        let lines: Vec<String> = if b == "<" || b == "\u{27e8}" {
            let mut v: Vec<String> = (0..half)
                .map(|k| format!("{}{}", " ".repeat(half - k - 1), slash))
                .collect();
            v.extend((0..half).map(|k| format!("{}{}", " ".repeat(k), bslash)));
            v
        } else if b == ">" || b == "\u{27e9}" {
            let mut v: Vec<String> = (0..half)
                .map(|k| format!("{}{}", " ".repeat(k), bslash))
                .collect();
            v.extend((0..half).map(|k| format!("{}{}", " ".repeat(half - k - 1), slash)));
            v
        } else {
            vec![vert.to_string(); height]
        };
        Pict::new(&lines.join("\n"), half as i64)
    };
    (make(lb), make(rb))
}

/// The pretty form of a quantum object.
pub fn pretty(e: &Expr, unicode: bool, p: PrettyPrint<'_>) -> Option<Pict> {
    let i = info(e)?;
    // An `Atom`, printed as one.
    if i.is(QRole::OracleGateFunction) {
        return None;
    }
    let a = e.args();
    if super::cg::is_coefficient(&i) {
        return Some(super::cg::pretty(e, &i, p));
    }
    if i.is(QRole::Tr) {
        let f = p(&e.args()[0]);
        let f = lf(&f, &[Part::Str(&format!("{}(", i.name()))]);
        return Some(rf(&f, &[Part::Str(")")]));
    }
    if i.is(QRole::WignerD) {
        return Some(super::spin::print::wigner_d_pretty(e, p));
    }
    if i.is(QRole::HilbertSpace) {
        let wrap = |x: &Expr, f: Pict| {
            if super::registry::is(x, QRole::DirectSumHilbertSpace)
                || super::registry::is(x, QRole::TensorProductHilbertSpace)
            {
                parens(&f, "(", ")")
            } else {
                f
            }
        };
        return Some(match i.role() {
            QRole::ComplexSpace => Pict::atom("C").pow(&p(&a[0])),
            QRole::L2 => Pict::atom("L").pow(&Pict::atom("2")),
            QRole::FockSpace => Pict::atom("F"),
            QRole::TensorProductHilbertSpace | QRole::DirectSumHilbertSpace => {
                let op = match (i.role() == QRole::DirectSumHilbertSpace, unicode) {
                    (true, true) => " \u{2295} ",
                    (true, false) => " + ",
                    (false, true) => " \u{2a02} ",
                    (false, false) => " x ",
                };
                let mut f = Pict::atom("");
                for (k, x) in a.iter().enumerate() {
                    let px = p(x);
                    let next = wrap(x, px);
                    f = rf(&f, &[Part::Pict(&next)]);
                    if k != a.len() - 1 {
                        f = rf(&f, &[Part::Str(op)]);
                    }
                }
                f
            }
            QRole::TensorPowerHilbertSpace => {
                let ex = p(&a[1]);
                let ex = rf(
                    &Pict::atom(if unicode { "\u{2a02}" } else { "x" }),
                    &[Part::Pict(&ex)],
                );
                p(&a[0]).pow(&ex)
            }
            _ => Pict::atom("H"),
        });
    }
    if i.is(QRole::OuterProduct) {
        let k = pretty(&a[0], unicode, p)?;
        let b = pretty(&a[1], unicode, p)?;
        return Some(rf(&k, &[Part::Pict(&b)]));
    }
    if i.is(QRole::InnerProduct) {
        let bi = info(&a[0])?;
        let ki = info(&a[1])?;
        let bra = contents_pretty(&a[0], &bi, unicode, p);
        let ket = contents_pretty(&a[1], &ki, unicode, p);
        let h = bra.height().max(ket.height());
        let (lb, _) = pretty_brackets(&bi, h, unicode);
        let (cb, rb) = pretty_brackets(&ki, h, unicode);
        let f = lf(&bra, &[Part::Pict(&lb)]);
        let f = rf(&f, &[Part::Pict(&cb)]);
        let f = rf(&f, &[Part::Pict(&ket)]);
        return Some(rf(&f, &[Part::Pict(&rb)]));
    }
    if i.is(QRole::Commutator) || i.is(QRole::AntiCommutator) {
        let pa0 = p(&a[0]);
        let f = rf(&pa0, &[Part::Pict(&Pict::atom(","))]);
        let pa1 = p(&a[1]);
        let f = rf(&f, &[Part::Pict(&pa1)]);
        let (l, r) = if i.is(QRole::Commutator) {
            ("[", "]")
        } else {
            ("{", "}")
        };
        return Some(parens(&f, l, r));
    }
    if i.is(QRole::TensorProduct) {
        let mut f = Pict::atom("");
        for (k, x) in a.iter().enumerate() {
            let px = p(x);
            let next = if is_add_mul(x) {
                parens(&px, "(", ")")
            } else {
                px
            };
            f = rf(&f, &[Part::Pict(&next)]);
            if k != a.len() - 1 {
                f = rf(&f, &[Part::Str(if unicode { "\u{2a02} " } else { "x " })]);
            }
        }
        return Some(f);
    }
    if i.is(QRole::Gate) {
        return Some(super::gate::print::gate_pretty(e, &i, p));
    }
    if i.is(QRole::QExpr) {
        let c = contents_pretty(e, &i, unicode, p);
        if i.is(QRole::StateBase) {
            let (lb, rb) = pretty_brackets(&i, c.height(), unicode);
            let f = lf(&c, &[Part::Pict(&lb)]);
            return Some(rf(&f, &[Part::Pict(&rb)]));
        }
        return Some(c);
    }
    None
}

/// `IntQubitState._print_label`: the integer value.
fn int_label(e: &Expr) -> String {
    match Context::global().qubit_as_int(e) {
        Ok(n) => crate::display::to_str(&n),
        Err(_) => String::new(),
    }
}

/// `_print_subscript_pretty(a, b)`.
pub(crate) fn subscript_pretty(a: &Pict, b: &Pict) -> Pict {
    let top = Pict::laid_form(
        b.left(&[Part::Str(&" ".repeat(a.width() as usize))]),
        binding::ATOM,
    );
    let bot = Pict::laid_form(
        a.right(&[Part::Str(&" ".repeat(b.width() as usize))]),
        binding::ATOM,
    );
    Pict::laid_form(bot.below(&[Part::Pict(&top)]), binding::POW)
}
