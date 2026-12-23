//! Reuse held-language arity/order adapters in the legacy corpus term reader.
use crate::Fail;
use bela_core::{Context, Expr};
use bela_language::{Session, Value};

pub(crate) fn native_call(c: &Context, head: &str, args: &[Expr]) -> Result<Expr, Fail> {
    let s = Session::with_context(c.clone());
    let call = s.call_value(head, args.iter().cloned().map(Value::Expr).collect());
    s.native_expression(&call).map_err(Fail::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rubi, eval::Ev};
    use bela_core::{Func, Node};
    use bela_language::term;

    #[test]
    fn corpus_terms_share_the_public_special_function_adapters() {
        bela_engine::install_all();
        let c = Context::new();
        let rubi = Rubi::load(&c, "").unwrap();
        let mut ev = Ev {
            rubi: &rubi,
            c: &c,
            names: &[],
            binds: &vec![],
            locals: vec![],
            depth: 0,
        };
        let mut s = Session::with_context(c.clone());
        for source in [
            "Gamma[a,z]",
            "Gamma[a,z,w]",
            "PolyGamma[z]",
            "ProductLog[-1,z]",
            "ProductLog[0,z]",
        ] {
            let actual = ev.expr(&term::parse(source).unwrap()).unwrap();
            let value = s.evaluate(source).unwrap();
            assert_eq!(actual, s.native_expression(&value).unwrap(), "{source}");
        }
        let gamma = ev.expr(&term::parse("Gamma[a,z]").unwrap()).unwrap();
        assert!(matches!(gamma.node(), Node::Func(Func::Uppergamma, a) if a.len() == 2));
        let product = ev.expr(&term::parse("ProductLog[-1,z]").unwrap()).unwrap();
        assert!(
            matches!(product.node(), Node::Func(Func::LambertW, a) if a[0] == c.symbol("z") && a[1] == c.integer(-1))
        );
    }
}
