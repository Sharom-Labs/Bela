//! Functions (`_print_Function` and the per-function printers).
//!
//! SymPy picks a function's printer by class name, so a function is drawn
//! here by its name; an undefined function always in the generic form,
//! its name (as a symbol) before its bracketed arguments.

use crate::expr::{Expr, Func, Node};
use crate::number::Number;
use crate::order::{sort_key, sympy_args};

use super::stringpict::binding::{FUNC, MUL, OPEN};
use super::stringpict::{Part, Pict, next};
use super::symbology::{
    hobj, is_subscriptable_in_unicode, pretty_atom, pretty_symbol, tables, vobj,
};
use super::{Obj, PrettyPrinter};

/// The options of `_print_Function(e, sort, func_name, left, right)`.
#[derive(Clone, Debug)]
pub(crate) struct FnOpts {
    pub sort: bool,
    pub func_name: Option<String>,
    pub left: String,
    pub right: String,
}

impl Default for FnOpts {
    fn default() -> FnOpts {
        FnOpts {
            sort: false,
            func_name: None,
            left: "(".into(),
            right: ")".into(),
        }
    }
}

impl FnOpts {
    fn named(name: &str) -> FnOpts {
        FnOpts {
            func_name: Some(name.into()),
            ..FnOpts::default()
        }
    }
}

/// A function application: `name(args)` with the binding of a function
/// and its parts kept for a power to fold in.
pub(super) fn applied(func: Pict, args: Pict) -> Pict {
    let mut p = Pict::laid_form(next(&[Part::Pict(&func), Part::Pict(&args)]), FUNC);
    p.func = Some(Box::new((func, args)));
    p
}

/// The name of the function `e` applies, and whether it is undefined.
fn function_name(e: &Expr) -> (String, bool) {
    match e.node() {
        Node::Func(f, _) => (f.name().to_string(), false),
        Node::Apply(h, _) => (h.name().to_string(), h.is_undefined()),
        _ => (crate::order::class_name(e).to_string(), false),
    }
}

/// The Greek letter `name`.
fn greek(name: &str) -> &'static str {
    tables::greek(name).unwrap_or_default()
}

impl PrettyPrinter<'_> {
    /// `_print_Function(e, ...)`: `name(args)`.
    pub(crate) fn function_form(&mut self, e: &Expr, o: &FnOpts) -> Pict {
        let mut args = sympy_args(e);
        if o.sort {
            crate::order::sort_by_key(&mut args, sort_key);
        }
        let name = o.func_name.clone().unwrap_or_else(|| function_name(e).0);
        let func = self.print_symbol_named(&name);
        let objs: Vec<Obj> = args.iter().map(Obj::from).collect();
        let a = self.seq(&objs, None, None);
        let a = Pict::laid_atom(
            a.parens_with(Some(&o.left), Some(&o.right), false)
                .unwrap_or_else(|| a.parens()),
        );
        applied(func, a)
    }

    /// `_print_Function(e, func_name=name)`.
    fn named(&mut self, e: &Expr, name: &str) -> Pict {
        self.function_form(e, &FnOpts::named(name))
    }

    /// `_print_Function(e)`.
    fn generic(&mut self, e: &Expr) -> Pict {
        self.function_form(e, &FnOpts::default())
    }

    /// A name chosen by the Unicode setting.
    fn uname(&self, unicode: &str, ascii: &str) -> String {
        if self.unicode { unicode } else { ascii }.to_string()
    }

    /// `_print(f(...))` for a function application.
    pub(super) fn print_function(&mut self, e: &Expr) -> Pict {
        let (name, undefined) = function_name(e);
        if undefined {
            return self.generic(e);
        }
        let a = sympy_args(e);
        let u = self.unicode;
        match name.as_str() {
            "re" if self.native && matches!(e.node(), Node::Func(Func::Re, _)) => {
                self.named(e, "Re")
            }
            "im" if self.native && matches!(e.node(), Node::Func(Func::Im, _)) => {
                self.named(e, "Im")
            }
            "Piecewise" => self.print_piecewise(&a),
            // Not a `Function` in SymPy: printed by `emptyPrinter`.
            "Min" | "Max" => self.empty(e),
            "atan2" => {
                let s = self.seq_exprs(&a, None, None);
                let s = Pict::laid_atom(s.parens());
                Pict::laid_atom(s.left1("atan2"))
            }
            "exp" | "exp_polar" => {
                let base = Pict::atom(&pretty_atom("Exp1", Some("e"), false).unwrap_or_default());
                base.pow(&self.print(&a[0]))
            }
            "Abs" => {
                let p = self.print(&a[0]);
                Pict::laid_atom(p.parens_of("|", "|"))
            }
            "conjugate" => {
                let p = self.print(&a[0]);
                let bar = hobj("_", p.width());
                Pict::laid_atom(p.above1(bar.as_str()))
            }
            "adjoint" => {
                let p = self.print(&a[0]);
                p.pow(&Pict::atom(if u { "\u{2020}" } else { "+" }))
            }
            "floor" | "ceiling" if u => {
                let p = self.print(&a[0]);
                let (l, r) = if name == "floor" {
                    ("lfloor", "rfloor")
                } else {
                    ("lceil", "rceil")
                };
                Pict::laid_atom(p.parens_of(l, r))
            }
            "factorial" | "factorial2" | "subfactorial" => {
                let x = &a[0];
                let mut p = self.print(x);
                let plain = matches!(x.as_number(), Some(Number::Integer(i)) if !i.is_negative())
                    || matches!(x.node(), Node::Symbol(_));
                if !plain {
                    p = Pict::laid_atom(p.parens());
                }
                Pict::laid_atom(match name.as_str() {
                    "factorial" => p.right1("!"),
                    "factorial2" => p.right1("!!"),
                    _ => p.left1("!"),
                })
            }
            "binomial" => self.print_binomial(&a[0], &a[1]),
            // `<x - a>**n`
            "SingularityFunction" => {
                let c = a[0].context();
                let diff = c
                    .add([a[0].clone(), c.neg_(&a[1])])
                    .unwrap_or_else(|_| a[0].clone());
                let shift = self.print(&diff);
                let n = self.print(&a[2]);
                let base = if u {
                    let b = Pict::laid_atom(Pict::atom("<").right1(&shift));
                    Pict::laid_atom(b.right1(">"))
                } else {
                    super::seq_layout(&[shift], Some("<"), Some(">"), " ", true)
                };
                base.pow(&n)
            }
            "hyper" => self.print_hyper(&a),
            "meijerg" => self.print_meijerg(&a),
            "Heaviside" => {
                let fname = self.uname(greek("theta"), "Heaviside");
                let half = a.get(1).is_some_and(|h| {
                    matches!(h.as_number(), Some(Number::Rational(r))
                        if r.numer().is_one() && r.denom().to_i64() == Some(2))
                });
                if half {
                    let p = Pict::laid_atom(self.print(&a[0]).parens());
                    Pict::laid_atom(p.left1(fname.as_str()))
                } else {
                    self.named(e, &fname)
                }
            }
            "DiracDelta" if u => {
                let delta = greek("delta");
                if a.len() == 2 {
                    let b = Pict::laid_atom(self.print(&a[1]).parens());
                    let c = Pict::laid_atom(self.print(&a[0]).parens());
                    let p = Pict::atom(delta).pow(&b);
                    let p = Pict::laid_atom(p.right1(" "));
                    return Pict::laid_atom(p.right1(&c));
                }
                let p = Pict::laid_atom(self.print(&a[0]).parens());
                Pict::laid_atom(p.left1(delta))
            }
            "gamma" | "uppergamma" => {
                let n = self.uname(greek("Gamma"), "Gamma");
                self.named(e, &n)
            }
            "lowergamma" => {
                let n = self.uname(greek("gamma"), "lowergamma");
                self.named(e, &n)
            }
            "beta" => {
                let n = self.uname(greek("Beta"), "B");
                self.named(e, &n)
            }
            "betainc" => self.named(e, "B'"),
            "betainc_regularized" => self.named(e, "I"),
            "lerchphi" => {
                let n = self.uname(greek("Phi"), "lerchphi");
                self.named(e, &n)
            }
            "dirichlet_eta" => {
                let n = self.uname(greek("eta"), "dirichlet_eta");
                self.named(e, &n)
            }
            "polylog" | "expint" => {
                let sub = self.print(&a[0]);
                if u && is_subscriptable_in_unicode(sub.picture.iter().map(String::as_str)) {
                    let prefix = if name == "polylog" { "Li" } else { "E" };
                    let fname = format!("{prefix}_{}", sub.joined());
                    let func = self.print_symbol_named(&fname);
                    let args = self.seq_exprs(&a[1..2], None, None);
                    return applied(func, Pict::laid_atom(args.parens()));
                }
                self.generic(e)
            }
            "Chi" => {
                let args = self.seq_exprs(&a, None, None);
                applied(Pict::atom("Chi"), Pict::laid_atom(args.parens()))
            }
            "elliptic_e" => {
                let p0 = self.print(&a[0]);
                let p = if a.len() == 1 {
                    p0
                } else {
                    let p1 = self.print(&a[1]);
                    self.vseparator(p0, p1, None, None, "", false)
                };
                let p = Pict::laid_atom(p.parens());
                Pict::laid_atom(p.left1("E"))
            }
            "elliptic_k" => {
                let p = Pict::laid_atom(self.print(&a[0]).parens());
                Pict::laid_atom(p.left1("K"))
            }
            "elliptic_f" => {
                let (p0, p1) = (self.print(&a[0]), self.print(&a[1]));
                let p = Pict::laid_atom(self.vseparator(p0, p1, None, None, "", false).parens());
                Pict::laid_atom(p.left1("F"))
            }
            "elliptic_pi" => {
                let n = self.uname(greek("Pi"), "Pi");
                let (p0, p1) = (self.print(&a[0]), self.print(&a[1]));
                let p = if a.len() == 2 {
                    self.vseparator(p0, p1, None, None, "", false)
                } else {
                    let p2 = self.print(&a[2]);
                    let q = self.vseparator(p1, p2, None, None, "", false);
                    let q = Pict::laid_atom(q.left1("; "));
                    Pict::laid_atom(q.left1(&p0))
                };
                let p = Pict::laid_atom(p.parens());
                Pict::laid_atom(p.left1(n.as_str()))
            }
            "owens_t" => self.named(e, "T"),
            "mathieuc" => self.named(e, "C"),
            "mathieus" => self.named(e, "S"),
            "mathieucprime" => self.named(e, "C'"),
            "mathieusprime" => self.named(e, "S'"),
            "fresnels" => self.named(e, "S"),
            "fresnelc" => self.named(e, "C"),
            "airyai" => self.named(e, "Ai"),
            "airybi" => self.named(e, "Bi"),
            "airyaiprime" => self.named(e, "Ai'"),
            "airybiprime" => self.named(e, "Bi'"),
            "LambertW" => self.named(e, "W"),
            "Mod" => {
                let mut p = self.print(&a[0]);
                if p.bind() > MUL {
                    p = Pict::laid_atom(p.parens());
                }
                let p = Pict::laid_atom(p.right1(" mod "));
                let mut p = Pict::laid_atom(p.right1(&self.print(&a[1])));
                p.binding = Some(OPEN);
                p
            }
            "euler" => self.number_function(&a, "E"),
            "catalan" => self.number_function(&a, "C"),
            "bernoulli" | "bell" => self.number_function(&a, "B"),
            "lucas" => self.number_function(&a, "L"),
            "fibonacci" => self.number_function(&a, "F"),
            "tribonacci" => self.number_function(&a, "T"),
            "stieltjes" => {
                let n = self.uname(greek("gamma"), "stieltjes");
                self.number_function(&a, &n)
            }
            "primenu" | "primeomega" => {
                let p = Pict::laid_atom(self.print(&a[0]).parens());
                let n = if name == "primenu" {
                    self.uname(greek("nu"), "nu")
                } else {
                    self.uname(greek("Omega"), "Omega")
                };
                Pict::laid_atom(p.left1(n.as_str()))
            }
            "KroneckerDelta" => self.print_kronecker(&a),
            _ => self.generic(e),
        }
    }

    /// `_print_binomial`: the two numbers stacked in brackets.
    fn print_binomial(&mut self, n: &Expr, k: &Expr) -> Pict {
        let (np, kp) = (self.print(n), self.print(k));
        let bar = " ".repeat(np.width().max(kp.width()).max(0) as usize);
        let p = Pict::laid_atom(kp.above1(bar.as_str()));
        let p = Pict::laid_atom(p.above1(&np));
        let mut p = Pict::laid_atom(p.parens_of("(", ")"));
        p.baseline = (p.baseline + 1).div_euclid(2);
        p
    }

    /// `_print_KroneckerDelta`: the delta with its two indices below.
    fn print_kronecker(&mut self, a: &[Expr]) -> Pict {
        let p = self.print(&a[0]);
        let p = Pict::laid_atom(p.right1(&Pict::atom(",")));
        let b = Pict::laid_atom(p.right1(&self.print(&a[1])));
        let d = if self.unicode {
            Pict::new(&pretty_symbol("delta", false), 0)
        } else {
            Pict::new("d", 0)
        };
        let top = Pict::laid(b.left1(" ".repeat(d.width() as usize).as_str()));
        let bot = Pict::laid(d.right1(" ".repeat(b.width() as usize).as_str()));
        Pict::laid_form(bot.below1(&top), super::binding::POW)
    }

    /// `_print_number_function(e, name)`: `name` with the first argument
    /// as a subscript, and the second in brackets.
    fn number_function(&mut self, a: &[Expr], name: &str) -> Pict {
        let arg = self.print(&a[0]);
        let pad = Pict::atom(&" ".repeat(arg.width().max(0) as usize));
        let pad = Pict::laid_atom(pad.below1(&arg));
        let p = Pict::laid_atom(Pict::atom(name).right1(&pad));
        if a.len() == 1 {
            return p;
        }
        let args = self.seq_exprs(&a[1..2], None, None);
        applied(p, Pict::laid_atom(args.parens()))
    }

    /// `_hprint_vseparator(p1, p2, left, right, delimiter,
    /// ifascii_nougly)`: two pictures with a bar between them.
    pub(crate) fn vseparator(
        &mut self,
        p1: Pict,
        p2: Pict,
        left: Option<&str>,
        right: Option<&str>,
        delimiter: &str,
        ifascii_nougly: bool,
    ) -> Pict {
        if ifascii_nougly && !self.unicode {
            let items = [Obj::Pict(p1), Obj::Str("|".into()), Obj::Pict(p2)];
            return self.seq_with(&items, left, right, delimiter, &|_| false, true);
        }
        let pair = [Obj::Pict(p1.clone()), Obj::Pict(p2.clone())];
        let tmp = self.seq_with(&pair, left, right, delimiter, &|_| false, true);
        let bar = Pict::new(&vobj("|", tmp.height()).unwrap_or_default(), tmp.baseline);
        let items = [Obj::Pict(p1), Obj::Pict(bar), Obj::Pict(p2)];
        self.seq_with(&items, left, right, delimiter, &|_| false, true)
    }
}
