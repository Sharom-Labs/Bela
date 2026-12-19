//! Independent non-executing decoder for a small exact arithmetic grammar.
//! No compatibility parser, target runtime, printer, or equivalence oracle.
use crate::Verdict;
use bela_core::{Context, Expr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticText {
    Plain,
    Latex,
    Caret,
    Infix,
    FixedFortran,
}

struct Parser<'a> {
    src: &'a str,
    ctx: &'a Context,
    syntax: ArithmeticText,
    powers: u8,
}
impl Parser<'_> {
    fn take(&mut self, token: &str) -> bool {
        self.src = self.src.trim_start_matches([' ', '\t']);
        if let Some(rest) = self.src.strip_prefix(token) {
            self.src = rest;
            true
        } else {
            false
        }
    }
    fn integer(&mut self) -> Option<i64> {
        self.src = self.src.trim_start_matches([' ', '\t']);
        let n = self.src.bytes().take_while(u8::is_ascii_digit).count();
        let literal = &self.src[..n];
        if n == 0 || n > 6 || (n > 1 && literal.starts_with('0')) {
            return None;
        }
        self.src = &self.src[n..];
        literal.parse().ok()
    }
    fn expr(&mut self, depth: u8) -> Option<Expr> {
        if depth > 8 {
            return None;
        }
        let mut lhs = self.term(depth)?;
        loop {
            let sub = if self.take("+") {
                false
            } else if self.take("-") {
                true
            } else {
                break;
            };
            let rhs = self.term(depth)?;
            lhs = if sub {
                self.ctx.sub(&lhs, &rhs).ok()?
            } else {
                self.ctx.add([lhs, rhs]).ok()?
            };
        }
        Some(lhs)
    }
    fn term(&mut self, depth: u8) -> Option<Expr> {
        let mut lhs = self.factor(depth)?;
        loop {
            let mul = match self.syntax {
                ArithmeticText::Latex => "\\cdot ",
                _ => "*",
            };
            if self.take(mul) {
                lhs = self.ctx.mul([lhs, self.factor(depth)?]).ok()?;
            } else if self.syntax == ArithmeticText::Plain && self.take("/") {
                let rhs = self.factor(depth)?;
                if !rhs.as_number().is_some_and(|n| n.as_integer().is_some()) || rhs.is_zero() {
                    return None;
                }
                lhs = self.ctx.div(&lhs, &rhs).ok()?;
            } else {
                break;
            }
        }
        Some(lhs)
    }
    fn factor(&mut self, depth: u8) -> Option<Expr> {
        let neg = self.take("-");
        let mut atom = if self.take("(") {
            let inner = self.expr(depth + 1)?;
            if !self.take(")") {
                return None;
            }
            inner
        } else if self.src.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            self.ctx.int(self.integer()?)
        } else {
            let b = *self.src.as_bytes().first()?;
            // Single lowercase ASCII letters have uniform scalar meaning in
            // this grammar; no aliases, implicit products or TeX commands.
            if !b.is_ascii_lowercase() {
                return None;
            }
            let name = &self.src[..1];
            self.src = &self.src[1..];
            self.ctx.symbol(name)
        };
        let pow = match self.syntax {
            ArithmeticText::Plain | ArithmeticText::FixedFortran => Some("**"),
            ArithmeticText::Latex => Some("^{"),
            ArithmeticText::Caret => Some("^"),
            ArithmeticText::Infix => None,
        };
        if pow.is_some_and(|pow| self.take(pow)) {
            self.powers = self.powers.checked_sub(1)?;
            let n = self.integer()?;
            if !(1..=8).contains(&n) || (self.syntax == ArithmeticText::Latex && !self.take("}")) {
                return None;
            }
            atom = self.ctx.pow(&atom, &self.ctx.int(n)).ok()?;
        }
        Some(if neg { -atom } else { atom })
    }
}

pub fn check_arithmetic_text(
    ctx: &Context,
    src: &str,
    syntax: ArithmeticText,
    expr: &Expr,
) -> Verdict {
    let unsupported = Verdict::Unknown {
        reason: "outside audited arithmetic grammar or structurally different expression",
    };
    if src.len() > 128 {
        return unsupported;
    }
    let src = if syntax == ArithmeticText::FixedFortran {
        match src.strip_prefix("      ") {
            Some(body) if src.len() <= 72 && !src.contains('\t') => body,
            _ => return unsupported,
        }
    } else {
        src
    };
    // Prevent host-token ambiguities (e.g. C decrement and comment openers).
    // Reject even spaced adjacent arithmetic signs for the source dialects.
    if matches!(
        syntax,
        ArithmeticText::Caret | ArithmeticText::Infix | ArithmeticText::FixedFortran
    ) && src
        .bytes()
        .filter(|&b| b != b' ' && b != b'\t')
        .collect::<Vec<_>>()
        .windows(2)
        .any(|p| matches!(p, b"--" | b"+-" | b"*-" | b"++"))
    {
        return unsupported;
    }
    let mut p = Parser {
        src,
        ctx,
        syntax,
        powers: 2,
    };
    if ctx.owns(expr) && p.expr(0).is_some_and(|e| e == *expr) && p.src.is_empty() {
        Verdict::ProvenByExactCheck {
            method: "independent arithmetic decoder and structural expression equality",
        }
    } else {
        unsupported
    }
}

#[cfg(test)]
#[path = "typed_text/tests.rs"]
mod tests;
