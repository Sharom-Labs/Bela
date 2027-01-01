//! The structural classes ([`Compound`] nodes), each to its printer.

use crate::expr::{Compound, Expr};

use super::PrettyPrinter;
use super::stringpict::Pict;

impl PrettyPrinter<'_> {
    /// A [`crate::expr::Node::Compound`] node.
    pub(super) fn print_compound(&mut self, e: &Expr, k: Compound, a: &[Expr]) -> Pict {
        use Compound::*;
        if let Some(c) = bela_matrices::MatClass::of(k) {
            return self.print_matrix(e, c, a);
        }
        if matches!(k, Lambda | IdentityFunction) {
            return self.print_class(e, k.name());
        }
        if k.is_relational() {
            return self.print_relational(k, a);
        }
        if k.is_set()
            && let Some(p) = self.print_set(e, k, a)
        {
            return p;
        }
        if k.is_vector()
            && let Some(p) = self.print_vector(e, k, a)
        {
            return p;
        }
        match k {
            // `ExprCondPair` is a `Tuple` in SymPy.
            Tuple | TupleArg | ExprCondPair => self.print_tuple(a),
            Not | And | Or | Xor | Nand | Nor | Implies | Equivalent => {
                self.print_logic(k, a, None)
            }
            ITE => self.print_ite(e),
            Contains => self.print_contains(e, a),
            Derivative => self.print_derivative(a),
            Subs => self.print_subs(a),
            Limit => self.print_limit(a),
            Sum => self.print_sum(a),
            Product => self.print_product(a),
            Integral | NonElementaryIntegral => self.print_integral(a),
            Order => self.print_order(a),
            AccumBounds => self.seq_exprs(&a[..2], Some("<"), Some(">")),
            CRootOf | RootSum => self.print_rootof(k, a),
            // `_print_SetExpr`
            SetExpr => {
                let set = Pict::laid_atom(self.print(&a[0]).parens());
                let name = self.print_symbol_named("SetExpr");
                Pict::laid_atom(name.right(&[super::stringpict::Part::Pict(&set)]))
            }
            // `_print_UnevaluatedExpr`
            UnevaluatedExpr => self.print(&a[0]),
            // `_print_RandomSymbol` is `_print_Symbol`.
            _ if bela_stats::class_of(e).is_some_and(|c| c.is_random_symbol()) => {
                match a[0].node() {
                    crate::expr::Node::Symbol(_) => self.print_symbol(&a[0], false),
                    _ => self.print(&a[0]),
                }
            }
            // `_print_RandomDomain`.
            _ if bela_stats::class_of(e).is_some_and(|c| c.is_domain()) => {
                use bela_stats::{DomainForm, domain_form};
                let (head, rest) = match domain_form(e) {
                    DomainForm::Boolean(b) => ("Domain: ", vec![self.print(&b)]),
                    DomainForm::Set(syms, set) => (
                        "Domain: ",
                        vec![self.print(&syms), Pict::atom(" in "), self.print(&set)],
                    ),
                    DomainForm::Symbols(syms) => ("Domain on ", vec![self.print(&syms)]),
                };
                let mut p = Pict::atom(head);
                for r in &rest {
                    p = Pict::laid_atom(p.right1(r));
                }
                p
            }
            // `_print_Expectation`, `_print_Variance`, `_print_Probability`
            // and `_print_Covariance`: `_print_Function` with their names.
            _ if let Some(c) = bela_stats::class_of(e)
                && matches!(
                    c,
                    bela_stats::StatsClass::Expectation
                        | bela_stats::StatsClass::Variance
                        | bela_stats::StatsClass::Probability
                        | bela_stats::StatsClass::Covariance
                ) =>
            {
                use bela_stats::StatsClass as S;
                let (name, l, r) = match c {
                    S::Expectation => ("E", "[", "]"),
                    S::Variance => ("Var", "(", ")"),
                    S::Probability => ("P", "(", ")"),
                    _ => ("Cov", "(", ")"),
                };
                let o = super::functions::FnOpts {
                    sort: false,
                    func_name: Some(name.into()),
                    left: l.into(),
                    right: r.into(),
                };
                self.function_form(e, &o)
            }
            // `_print_AssignmentBase`: `lhs op rhs`.
            _ if let Some(c) = bela_codegen::codegen_class(e)
                && c.is_assignment() =>
            {
                let op = c.op().unwrap_or_default();
                let op =
                    super::Pict::atom(&format!(" {} ", super::symbology::xsym(&op).unwrap_or(&op)));
                let (l, r) = (self.print(&a[0]), self.print(&a[1]));
                use super::stringpict::{Part, next};
                Pict::laid_atom(next(&[Part::Pict(&l), Part::Pict(&op), Part::Pict(&r)]))
            }
            _ => self.empty(e),
        }
    }

    /// `_print_ComplexRootOf` and `_print_RootSum`.
    fn print_rootof(&mut self, k: Compound, a: &[Expr]) -> Pict {
        use super::Obj;
        let lex = crate::display::PrintOrder::Monomial(crate::order::MonomialOrder::Lex, false);
        let poly = if matches!(a[0].node(), crate::expr::Node::Add(_)) {
            self.print_add(&a[0], Some(lex))
        } else {
            self.print(&a[0])
        };
        let mut items = vec![Obj::Pict(poly)];
        let name = if k == Compound::CRootOf {
            items.push(Obj::from(&a[1]));
            "CRootOf"
        } else {
            if !matches!(
                a[1].node(),
                crate::expr::Node::Compound(Compound::IdentityFunction, _)
            ) {
                items.push(Obj::from(&a[1]));
            }
            "RootSum"
        };
        let s = self.seq(&items, None, None);
        let s = Pict::laid_atom(s.parens());
        Pict::laid_atom(s.left1(name))
    }
}
