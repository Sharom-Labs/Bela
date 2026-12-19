//! The arithmetic of pretty forms (SymPy's `prettyForm.__add__`,
//! `__truediv__`, `__mul__` and `__pow__`): each operand is parenthesized
//! when it binds more weakly than the operation.

use super::binding::{ADD, DIV, FUNC, MUL, NEG, POW};
use super::{Part, Pict, next, py_index, stack};
use crate::pretty::symbology::xs;

/// The degree sign, which a product puts right after its factor.
const DEGREE: &str = "\u{b0}";

/// `stringPict(*p.parens())`.
fn parenthesized(p: &Pict) -> Pict {
    Pict::laid(p.parens())
}

/// One item of a product being laid out: a factor or a string.
enum Item {
    Str(String),
    Pict(Pict),
}

impl Item {
    /// `item == s`.
    fn is(&self, s: &str) -> bool {
        match self {
            Item::Str(t) => t == s,
            Item::Pict(p) => p.is(s),
        }
    }

    fn part(&self) -> Part<'_> {
        match self {
            Item::Str(s) => Part::Str(s),
            Item::Pict(p) => Part::Pict(p),
        }
    }
}

impl Pict {
    /// `self + others[0] + ...` (`prettyForm.__add__`): a negative term
    /// keeps its own minus sign.
    pub fn add(&self, others: &[Pict]) -> Pict {
        let first = if self.bind() > NEG {
            parenthesized(self)
        } else {
            self.clone()
        };
        let mut result: Vec<Pict> = vec![first];
        let mut plus = Vec::new();
        for arg in others {
            let arg = if arg.bind() > NEG {
                parenthesized(arg)
            } else {
                arg.clone()
            };
            plus.push(!arg.binds(NEG));
            result.push(arg);
        }
        let mut parts: Vec<Part<'_>> = vec![Part::Pict(&result[0])];
        for (arg, plus) in result[1..].iter().zip(plus) {
            if plus {
                parts.push(Part::Str(" + "));
            }
            parts.push(Part::Pict(arg));
        }
        Pict::laid_form(next(&parts), ADD)
    }

    /// `self / den` (`prettyForm.__truediv__`): a stacked fraction.
    pub fn div(&self, den: &Pict) -> Pict {
        let num = if self.binds(DIV) {
            parenthesized(self)
        } else {
            self.clone()
        };
        let den = if den.binds(DIV) {
            parenthesized(den)
        } else {
            den.clone()
        };
        let laid = if num.binds(NEG) {
            let num = num.right1(" ").0;
            stack(&[Part::Str(&num), Part::Line, Part::Pict(&den)])
        } else {
            stack(&[Part::Pict(&num), Part::Line, Part::Pict(&den)])
        };
        Pict::laid_form(laid, DIV)
    }

    /// `self * others[0] * ...` (`prettyForm.__mul__`): the factors joined
    /// by the multiplication sign, a leading `-1` shown as a minus sign.
    pub fn mul(&self, others: &[Pict]) -> Pict {
        if others.is_empty() {
            return self.clone();
        }
        let weak = |p: &Pict| p.bind() > MUL && !p.binds(NEG);
        let star = xs("*");
        let first = if weak(self) {
            parenthesized(self)
        } else {
            self.clone()
        };
        let mut result = vec![Item::Pict(first)];
        for arg in others {
            if arg.picture[0] != DEGREE {
                result.push(Item::Str(star.to_string()));
            }
            let arg = if weak(arg) {
                parenthesized(arg)
            } else {
                arg.clone()
            };
            result.push(Item::Pict(arg));
        }
        let mut i = 0;
        while i + 1 < result.len() {
            if result[i].is("-1") && result[i + 1].is(star) {
                result.drain(i..i + 2);
                result.insert(i, Item::Str("-".into()));
            }
            i += 1;
        }
        let negative = match &result[0] {
            Item::Str(s) => s.starts_with('-'),
            Item::Pict(p) => p.picture[0] == "-",
        };
        let bind = if negative {
            if result[0].is("-")
                && let Some(Item::Pict(right)) = result.get(1)
                && py_index(&right.picture, right.baseline).is_some_and(|l| l.starts_with('-'))
            {
                result[0] = Item::Str("- ".into());
            }
            NEG
        } else {
            MUL
        };
        let parts: Vec<Part<'_>> = result.iter().map(Item::part).collect();
        Pict::laid_form(next(&parts), bind)
    }

    /// `self ** b` (`prettyForm.__pow__`): the exponent raised after the
    /// base, or between a function's name and its arguments.
    pub fn pow(&self, b: &Pict) -> Pict {
        let mut b = if b.binds(POW) {
            parenthesized(b)
        } else {
            b.clone()
        };
        let mut a = self.clone();
        if a.bind() > FUNC {
            a = parenthesized(&a);
        } else if a.binds(FUNC) {
            if b.height() > 1 {
                a = parenthesized(&a);
            } else if let Some(f) = &self.func {
                let (name, args) = (&f.0, &f.1);
                b.baseline = name.baseline + b.height();
                let func = Pict::laid(name.right1(&b));
                return Pict::laid_atom(func.right1(args));
            }
        }
        let top = Pict::laid(b.left1(" ".repeat(a.width().max(0) as usize).as_str()));
        let bot = Pict::laid(a.right1(" ".repeat(b.width().max(0) as usize).as_str()));
        Pict::laid_form(bot.above1(&top), POW)
    }
}
