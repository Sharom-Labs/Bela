//! The functions with printers of their own (`_print_floor`,
//! `_print_gamma`, `_print_besselj`, ...), by name. Each takes the
//! exponent the function is raised to, as SymPy's do.

use crate::display::precedence::ATOM;
use crate::display::precedence::FUNC;
use crate::display::precedence::MUL;
use crate::display::to_str;
use crate::expr::{Compound, Expr, Func, Node};
use crate::order::{sort_key, sympy_args};

use super::super::LatexPrinter;
use super::super::kinds::is_atom;

type P<'p, 'a> = &'p mut LatexPrinter<'a>;

impl LatexPrinter<'_> {
    /// The printed arguments.
    fn targs(&mut self, a: &[Expr]) -> Vec<String> {
        a.iter().map(|x| self.print(x)).collect()
    }

    /// `\left(arg\right)` of the first argument.
    fn paren_arg(&mut self, a: &Expr) -> String {
        format!("\\left({}\\right)", self.print(a))
    }

    /// `sym^{exp}tex`, or `symtex`: a letter with the exponent before the
    /// arguments.
    fn letter(sym: &str, exp: Option<&str>, tex: &str) -> String {
        match exp {
            Some(e) => format!("{sym}^{{{e}}}{tex}"),
            None => format!("{sym}{tex}"),
        }
    }

    /// The per-function printer for `name`, if it has one.
    pub(super) fn special_function(
        &mut self,
        name: &str,
        e: &Expr,
        exp: Option<&str>,
    ) -> Option<String> {
        let a = sympy_args(e);
        let p = self;
        Some(match name {
            "Abs" => {
                let t = format!("\\left|{{{}}}\\right|", p.print(&a[0]));
                LatexPrinter::with_exp(t, exp)
            }
            "re" | "im" if p.native && matches!(e.node(), Node::Func(Func::Re | Func::Im, _)) => {
                let part = if name == "re" { "Re" } else { "Im" };
                let arg = p.print(&a[0]);
                LatexPrinter::do_exponent(
                    format!("\\operatorname{{{part}}}\\left({arg}\\right)"),
                    exp,
                )
            }
            "re" | "im" => {
                let arg = p.parenthesize(&a[0], ATOM);
                let t = match (p.s.gothic_re_im, name) {
                    (true, "re") => format!("\\Re{{{arg}}}"),
                    (true, _) => format!("\\Im{{{arg}}}"),
                    (false, _) => format!("\\operatorname{{{name}}}{{{arg}}}"),
                };
                LatexPrinter::do_exponent(t, exp)
            }
            // `adjoint._latex`
            "adjoint" => truthy_exponent(format!("{}^{{\\dagger}}", p.print(&a[0])), exp),
            "conjugate" => {
                let t = format!("\\overline{{{}}}", p.print(&a[0]));
                LatexPrinter::with_exp(t, exp)
            }
            "polar_lift" => {
                let arg = format!("{{\\left({} \\right)}}", p.print(&a[0]));
                match exp {
                    Some(x) => format!("\\operatorname{{polar\\_lift}}^{{{x}}}{arg}"),
                    None => format!("\\operatorname{{polar\\_lift}}{arg}"),
                }
            }
            "ExpBase" => {
                let base = if p.native { r"\mathrm{e}" } else { "e" };
                let t = format!("{base}^{{{}}}", p.print(&a[0]));
                LatexPrinter::do_exponent(t, exp)
            }
            "log" => {
                let argument = p.print(&a[0]);
                let t = if a.len() == 2 {
                    let base = p.print(&a[1]);
                    let subscript = if base.chars().count() == 1 {
                        base
                    } else {
                        format!("{{{base}}}")
                    };
                    format!("\\log_{subscript}{{\\left({argument} \\right)}}")
                } else {
                    let f = if p.s.ln_notation { "ln" } else { "log" };
                    format!("\\{f}{{\\left({argument} \\right)}}")
                };
                LatexPrinter::with_exp(t, exp)
            }
            "floor" | "ceiling" => {
                let (l, r) = if name == "floor" {
                    ("lfloor", "rfloor")
                } else {
                    ("lceil", "rceil")
                };
                let t = format!("\\left\\{l}{{{}}}\\right\\{r}", p.print(&a[0]));
                LatexPrinter::with_exp(t, exp)
            }
            "frac" => {
                let arg = p.print(&a[0]);
                match exp {
                    None => format!("\\operatorname{{frac}}{{\\left({arg}\\right)}}"),
                    Some(x) => format!("\\operatorname{{frac}}{{\\left({arg}\\right)}}^{{{x}}}"),
                }
            }
            "Min" | "Max" => {
                let mut args = a.clone();
                crate::order::sort_by_key(&mut args, sort_key);
                let t = format!(
                    "\\{}\\left({}\\right)",
                    name.to_lowercase(),
                    p.targs(&args).join(", ")
                );
                LatexPrinter::with_exp(t, exp)
            }
            "Mod" => {
                let (l, r) = (
                    p.parenthesize_strict(&a[0], MUL),
                    p.parenthesize_strict(&a[1], MUL),
                );
                match exp {
                    Some(x) => format!("\\left({l} \\bmod {r}\\right)^{{{x}}}"),
                    None => format!("{l} \\bmod {r}"),
                }
            }
            "factorial" | "factorial2" | "subfactorial" => {
                let arg = p.parenthesize(&a[0], FUNC);
                match name {
                    "factorial" => LatexPrinter::with_exp(format!("{arg}!"), exp),
                    "factorial2" => LatexPrinter::with_exp(format!("{arg}!!"), exp),
                    _ => LatexPrinter::do_exponent(format!("!{arg}"), exp),
                }
            }
            "binomial" => {
                let t = format!("{{\\binom{{{}}}{{{}}}}}", p.print(&a[0]), p.print(&a[1]));
                LatexPrinter::with_exp(t, exp)
            }
            "RisingFactorial" => {
                let base = p.parenthesize(&a[0], FUNC);
                let t = format!("{{{base}}}^{{\\left({}\\right)}}", p.print(&a[1]));
                LatexPrinter::do_exponent(t, exp)
            }
            "FallingFactorial" => {
                let sub = p.parenthesize(&a[1], FUNC);
                let t = format!("{{\\left({}\\right)}}_{{{sub}}}", p.print(&a[0]));
                LatexPrinter::do_exponent(t, exp)
            }
            "gamma" => {
                let t = p.paren_arg(&a[0]);
                LatexPrinter::letter(r"\Gamma", exp, &t)
            }
            "beta" => {
                // The f-string uses __format__, not str: Float delegates
                // to Decimal, including its exponent case and thresholds.
                let format_arg = |arg: &Expr| match arg.as_number() {
                    Some(crate::number::Number::Float(f)) => crate::display::float::float_format(f),
                    _ => to_str(arg),
                };
                let x = format_arg(&a[0]);
                let y = format_arg(a.get(1).unwrap_or(&a[0]));
                LatexPrinter::letter(
                    r"\operatorname{B}",
                    exp,
                    &format!("\\left({x}, {y}\\right)"),
                )
            }
            "betainc" | "betainc_regularized" => {
                let op = if name == "betainc" { "B" } else { "I" };
                let l = p.targs(&a);
                let tex = format!("\\left({}, {}\\right)", l[0], l[1]);
                match exp {
                    Some(x) => format!(
                        "\\operatorname{{{op}}}_{{({}, {})}}^{{{x}}}{tex}",
                        l[2], l[3]
                    ),
                    None => format!("\\operatorname{{{op}}}_{{({}, {})}}{tex}", l[2], l[3]),
                }
            }
            "uppergamma" | "lowergamma" => {
                let tex = format!("\\left({}, {}\\right)", p.print(&a[0]), p.print(&a[1]));
                let g = if name == "uppergamma" {
                    r"\Gamma"
                } else {
                    r"\gamma"
                };
                LatexPrinter::letter(g, exp, &tex)
            }
            "owens_t" => {
                let tex = format!("\\left({}, {}\\right)", p.print(&a[0]), p.print(&a[1]));
                LatexPrinter::letter("T", exp, &tex)
            }
            "Chi" => {
                let t = p.paren_arg(&a[0]);
                LatexPrinter::letter(r"\operatorname{Chi}", exp, &t)
            }
            "expint" => {
                let tex = p.paren_arg(&a[1]);
                let nu = p.print(&a[0]);
                match exp {
                    Some(x) => format!("\\operatorname{{E}}_{{{nu}}}^{{{x}}}{tex}"),
                    None => format!("\\operatorname{{E}}_{{{nu}}}{tex}"),
                }
            }
            "fresnels" | "fresnelc" | "elliptic_k" | "dirichlet_eta" | "airyai" | "airybi" => {
                let sym = match name {
                    "fresnels" => "S",
                    "fresnelc" => "C",
                    "elliptic_k" => "K",
                    "dirichlet_eta" => r"\eta",
                    "airyai" => "Ai",
                    _ => "Bi",
                };
                let t = p.paren_arg(&a[0]);
                LatexPrinter::letter(sym, exp, &t)
            }
            "airyaiprime" | "airybiprime" => {
                let n = if name == "airyaiprime" { "Ai" } else { "Bi" };
                let t = p.paren_arg(&a[0]);
                match exp {
                    Some(x) => format!("{{{n}^\\prime}}^{{{x}}}{t}"),
                    None => format!("{n}^\\prime{t}"),
                }
            }
            "elliptic_f" | "elliptic_e" | "elliptic_pi" => elliptic(p, name, &a, exp),
            "besselj" | "besseli" | "besselk" | "bessely" | "yn" | "jn" | "hankel1" | "hankel2"
            | "hn1" | "hn2" => {
                let sym = match name {
                    "besselj" => "J",
                    "besseli" => "I",
                    "besselk" => "K",
                    "bessely" => "Y",
                    "yn" => "y",
                    "jn" => "j",
                    "hankel1" => "H^{(1)}",
                    "hankel2" => "H^{(2)}",
                    "hn1" => "h^{(1)}",
                    _ => "h^{(2)}",
                };
                bessel(p, sym, &a, exp)
            }
            "hyper" | "meijerg" => {
                let tex = hyper_tex(p, name, &a);
                match exp {
                    Some(x) => format!("{{{tex}}}^{{{x}}}"),
                    None => tex,
                }
            }
            "zeta" => {
                let tex = if a.len() == 2 {
                    format!("\\left({}, {}\\right)", p.print(&a[0]), p.print(&a[1]))
                } else {
                    p.paren_arg(&a[0])
                };
                LatexPrinter::letter(r"\zeta", exp, &tex)
            }
            "stieltjes" => {
                let tex = if a.len() == 2 {
                    format!("_{{{}}}\\left({}\\right)", p.print(&a[0]), p.print(&a[1]))
                } else {
                    format!("_{{{}}}", p.print(&a[0]))
                };
                match exp {
                    Some(x) => format!("\\gamma{tex}^{{{x}}}"),
                    None => format!("\\gamma{tex}"),
                }
            }
            "lerchphi" => {
                let l = p.targs(&a);
                let tex = format!("\\left({}, {}, {}\\right)", l[0], l[1], l[2]);
                LatexPrinter::letter(r"\Phi", exp, &tex)
            }
            "polylog" => {
                let (s, z) = (p.print(&a[0]), p.print(&a[1]));
                match exp {
                    None => format!("\\operatorname{{Li}}_{{{s}}}\\left({z}\\right)"),
                    Some(x) => format!("\\operatorname{{Li}}_{{{s}}}^{{{x}}}\\left({z}\\right)"),
                }
            }
            "jacobi" | "gegenbauer" | "chebyshevt" | "chebyshevu" | "legendre"
            | "assoc_legendre" | "hermite" | "laguerre" | "assoc_laguerre" | "Ynm" | "Znm" => {
                let l = p.targs(&a);
                let t = match name {
                    "jacobi" => format!(
                        "P_{{{}}}^{{\\left({},{}\\right)}}\\left({}\\right)",
                        l[0], l[1], l[2], l[3]
                    ),
                    "gegenbauer" => format!(
                        "C_{{{}}}^{{\\left({}\\right)}}\\left({}\\right)",
                        l[0], l[1], l[2]
                    ),
                    "assoc_legendre" => format!(
                        "P_{{{}}}^{{\\left({}\\right)}}\\left({}\\right)",
                        l[0], l[1], l[2]
                    ),
                    "assoc_laguerre" => format!(
                        "L_{{{}}}^{{\\left({}\\right)}}\\left({}\\right)",
                        l[0], l[1], l[2]
                    ),
                    "Ynm" | "Znm" => format!(
                        "{}_{{{}}}^{{{}}}\\left({},{}\\right)",
                        &name[..1],
                        l[0],
                        l[1],
                        l[2],
                        l[3]
                    ),
                    _ => {
                        let sym = match name {
                            "chebyshevt" => "T",
                            "chebyshevu" => "U",
                            "legendre" => "P",
                            "hermite" => "H",
                            _ => "L",
                        };
                        format!("{sym}_{{{}}}\\left({}\\right)", l[0], l[1])
                    }
                };
                match exp {
                    Some(x) => format!("\\left({t}\\right)^{{{x}}}"),
                    None => t,
                }
            }
            "mathieuc" | "mathieus" | "mathieucprime" | "mathieusprime" => {
                let l = p.targs(&a);
                let ch = if name.starts_with("mathieuc") {
                    "C"
                } else {
                    "S"
                };
                let sup = if name.ends_with("prime") {
                    "^{\\prime}"
                } else {
                    ""
                };
                let e = match exp {
                    Some(x) if !x.is_empty() => format!("^{{{x}}}"),
                    _ => String::new(),
                };
                format!("{ch}{sup}\\left({}, {}, {}\\right){e}", l[0], l[1], l[2])
            }
            "DiracDelta" => {
                let t = if a.len() == 1 || a[1].is_zero() {
                    format!("\\delta\\left({}\\right)", p.print(&a[0]))
                } else {
                    format!(
                        "\\delta^{{\\left( {} \\right)}}\\left( {} \\right)",
                        p.print(&a[1]),
                        p.print(&a[0])
                    )
                };
                truthy_exponent(t, exp)
            }
            "SingularityFunction" => {
                let c = e.context();
                let shift = p.print(&c.sub_(&a[0], &a[1]));
                let power = p.print(&a[2]);
                match exp {
                    Some(x) => format!(
                        "{{\\left({{\\langle {shift} \\rangle}}^{{{power}}}\\right)}}^{{{x}}}"
                    ),
                    None => format!("{{\\left\\langle {shift} \\right\\rangle}}^{{{power}}}"),
                }
            }
            "Heaviside" => {
                let pa = crate::display::str::pargs(e);
                let t = format!("\\theta\\left({}\\right)", p.targs(&pa).join(", "));
                truthy_exponent(t, exp)
            }
            "KroneckerDelta" => {
                let (i, j) = (p.print(&a[0]), p.print(&a[1]));
                let t = if is_atom(&a[0]) && is_atom(&a[1]) {
                    format!("\\delta_{{{i} {j}}}")
                } else {
                    format!("\\delta_{{{i}, {j}}}")
                };
                match exp {
                    Some(x) => format!("\\left({t}\\right)^{{{x}}}"),
                    None => t,
                }
            }
            "LeviCivita" => {
                let l = p.targs(&a);
                let sep = if a.iter().all(is_atom) { " " } else { ", " };
                truthy_exponent(format!("\\varepsilon_{{{}}}", l.join(sep)), exp)
            }
            "bernoulli" | "genocchi" | "fibonacci" | "tribonacci" => {
                let letter = match name {
                    "bernoulli" => "B",
                    "genocchi" => "G",
                    "fibonacci" => "F",
                    _ => "T",
                };
                number_polynomial(p, letter, &a, exp)
            }
            "bell" => {
                if a.len() == 3 {
                    let t1 = format!("B_{{{}, {}}}", p.print(&a[0]), p.print(&a[1]));
                    let els = match a[2].node() {
                        Node::Compound(Compound::Tuple, xs) => xs.to_vec(),
                        _ => vec![a[2].clone()],
                    };
                    let t2 = format!("\\left({}\\right)", p.targs(&els).join(", "));
                    match exp {
                        Some(x) => format!("{t1}^{{{x}}}{t2}"),
                        None => t1 + &t2,
                    }
                } else {
                    number_polynomial(p, "B", &a, exp)
                }
            }
            "lucas" | "catalan" => {
                let l = if name == "lucas" { "L" } else { "C" };
                LatexPrinter::with_exp(format!("{l}_{{{}}}", p.print(&a[0])), exp)
            }
            "euler" => {
                let mut t = LatexPrinter::with_exp(format!("E_{{{}}}", p.print(&a[0])), exp);
                if a.len() > 1 {
                    t += &format!("\\left({}\\right)", p.print(&a[1]));
                }
                t
            }
            "mobius" => {
                let arg = p.print(&a[0]);
                match exp {
                    None => format!("\\mu\\left({arg}\\right)"),
                    Some(x) => format!("\\mu^{{{x}}}\\left({arg}\\right)"),
                }
            }
            "totient" | "reduced_totient" | "primenu" | "primeomega" => {
                let sym = match name {
                    "totient" => r"\phi",
                    "reduced_totient" => r"\lambda",
                    "primenu" => r"\nu",
                    _ => r"\Omega",
                };
                let arg = p.print(&a[0]);
                match exp {
                    Some(x) => format!("\\left({sym}\\left({arg}\\right)\\right)^{{{x}}}"),
                    None => format!("{sym}\\left({arg}\\right)"),
                }
            }
            "divisor_sigma" | "udivisor_sigma" => {
                let tex = if a.len() == 2 {
                    format!("_{}\\left({}\\right)", p.print(&a[1]), p.print(&a[0]))
                } else {
                    p.paren_arg(&a[0])
                };
                let s = if name == "divisor_sigma" {
                    r"\sigma"
                } else {
                    r"\sigma^*"
                };
                LatexPrinter::letter(s, exp, &tex)
            }
            // `_print_UnifiedTransform`
            "MellinTransform"
            | "InverseMellinTransform"
            | "LaplaceTransform"
            | "InverseLaplaceTransform"
            | "FourierTransform"
            | "InverseFourierTransform"
            | "SineTransform"
            | "InverseSineTransform"
            | "CosineTransform"
            | "InverseCosineTransform" => {
                let inverse = name.starts_with("Inverse");
                let s = match name.trim_start_matches("Inverse") {
                    "MellinTransform" => "M",
                    "LaplaceTransform" => "L",
                    "FourierTransform" => "F",
                    "SineTransform" => "SIN",
                    _ => "COS",
                };
                format!(
                    "\\mathcal{{{s}}}{}_{{{}}}\\left[{}\\right]\\left({}\\right)",
                    if inverse { "^{-1}" } else { "" },
                    p.print(&e.args()[1]),
                    p.print(&e.args()[0]),
                    p.print(&e.args()[2])
                )
            }
            "LambertW" => {
                let arg0 = p.print(&a[0]);
                let e = exp.map_or(String::new(), |x| format!("^{{{x}}}"));
                if a.len() == 1 {
                    format!("W{e}\\left({arg0}\\right)")
                } else {
                    format!("W{e}_{{{}}}\\left({arg0}\\right)", p.print(&a[1]))
                }
            }
            _ => return None,
        })
    }
}

/// `\left(tex\right)^{exp}` when the exponent is truthy (`if exp:`).
fn truthy_exponent(tex: String, exp: Option<&str>) -> String {
    match exp {
        Some(x) if !x.is_empty() => format!("\\left({tex}\\right)^{{{x}}}"),
        _ => tex,
    }
}

/// `_print_elliptic_f`, `_print_elliptic_e` and `_print_elliptic_pi`.
fn elliptic(p: P<'_, '_>, name: &str, a: &[Expr], exp: Option<&str>) -> String {
    let l = p.targs(a);
    let (sym, tex) = match (name, l.len()) {
        ("elliptic_pi", 3) => (
            r"\Pi",
            format!("\\left({}; {}\\middle| {}\\right)", l[0], l[1], l[2]),
        ),
        ("elliptic_pi", _) => (r"\Pi", format!("\\left({}\\middle| {}\\right)", l[0], l[1])),
        ("elliptic_e", 1) => ("E", format!("\\left({}\\right)", l[0])),
        ("elliptic_e", _) => ("E", format!("\\left({}\\middle| {}\\right)", l[0], l[1])),
        _ => ("F", format!("\\left({}\\middle| {}\\right)", l[0], l[1])),
    };
    LatexPrinter::letter(sym, exp, &tex)
}

/// `_hprint_BesselBase(expr, exp, sym)`: `sym_{order}\left(argument\right)`.
fn bessel(p: P<'_, '_>, sym: &str, a: &[Expr], exp: Option<&str>) -> String {
    let mut tex = sym.to_string();
    let mut need_exp = false;
    if let Some(x) = exp {
        if tex.contains('^') {
            need_exp = true;
        } else {
            tex = format!("{tex}^{{{x}}}");
        }
    }
    let tex = format!(
        "{tex}_{{{}}}\\left({}\\right)",
        p.print(&a[0]),
        p.print(&a[1])
    );
    if need_exp {
        LatexPrinter::do_exponent(tex, exp)
    } else {
        tex
    }
}

/// `__print_number_polynomial(expr, letter, exp)`: `B_{n}` or
/// `B_{n}\left(x\right)`.
fn number_polynomial(p: P<'_, '_>, letter: &str, a: &[Expr], exp: Option<&str>) -> String {
    let n = p.print(&a[0]);
    if a.len() == 2 {
        let x = p.print(&a[1]);
        return match exp {
            Some(e) => format!("{letter}_{{{n}}}^{{{e}}}\\left({x}\\right)"),
            None => format!("{letter}_{{{n}}}\\left({x}\\right)"),
        };
    }
    LatexPrinter::with_exp(format!("{letter}_{{{n}}}"), exp)
}

/// `_print_hyper` and `_print_meijerg` (without the exponent).
fn hyper_tex(p: P, name: &str, a: &[Expr]) -> String {
    let items = |e: &Expr| crate::build::hyper_node::tuple_items(e).to_vec();
    // `_hprint_vec`
    let mut vec = |v: &[Expr]| p.targs(v).join(", ");
    if name == "hyper" {
        let (ap, bq) = (items(&a[0]), items(&a[1]));
        let z = vec(std::slice::from_ref(&a[2]));
        return format!(
            r"{{{{}}_{{{}}}F_{{{}}}\left(\begin{{matrix}} {} \\ {} \end{{matrix}}\middle| {{{}}} \right)}}",
            ap.len(),
            bq.len(),
            vec(&ap),
            vec(&bq),
            z
        );
    }
    let (pa, pb) = (items(&a[0]), items(&a[1]));
    let (an, ao) = (items(&pa[0]), items(&pa[1]));
    let (bm, bo) = (items(&pb[0]), items(&pb[1]));
    let z = vec(std::slice::from_ref(&a[2]));
    format!(
        r"{{G_{{{}, {}}}^{{{}, {}}}\left(\begin{{matrix}} {} & {} \\{} & {} \end{{matrix}} \middle| {{{}}} \right)}}",
        an.len() + ao.len(),
        bm.len() + bo.len(),
        bm.len(),
        an.len(),
        vec(&an),
        vec(&ao),
        vec(&bm),
        vec(&bo),
        z
    )
}
