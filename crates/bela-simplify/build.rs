//! Compile trace-only counterparts; the ordinary method bodies are untouched.
use quote::{ToTokens, format_ident, quote};
use std::{collections::HashMap, env, fs, path::PathBuf};
use syn::{
    Expr, FnArg, ImplItem, Item, Pat, Token,
    parse::Parser,
    punctuated::Punctuated,
    visit_mut::{self, VisitMut},
};
const FILES: &[&str] = &[
    "fu.rs",
    "fu/angle_rules.rs",
    "fu/factorization.rs",
    "fu/power_rules.rs",
    "fu/product_rules.rs",
    "fu/reciprocal_rules.rs",
    "fu/sum_rules.rs",
    "fu/tangent_rules.rs",
    "fu/trig_matching.rs",
    "fu/trig_split_filter.rs",
    "trigsimp.rs",
    "simplify.rs",
    "simplify/pipeline.rs",
    "simplify/normalization.rs",
    "simplify/inverses.rs",
    "simplify/floating.rs",
    "simplify/bessel.rs",
];
const OPAQUE: &[&str] = &[
    "cancel",
    "factor",
    "factor_terms",
    "together_deep",
    "powsimp",
    "signsimp",
    "mexpand_",
    "rewrite",
    "nsimplify",
    "radsimp",
    "logcombine",
    "expand_log_only",
    "normal",
    "gcd_terms_full",
    "nc_simplify",
    "combsimp",
    "hyperexpand",
    "expand_",
    "expand_with",
    "expand_log_full",
    "piecewise_fold",
    "piecewise_simplify",
    "kroneckersimp",
    "sum_simplify",
    "product_simplify",
    "integral_eval_simplify",
    "sum_eval_simplify",
    "product_eval_simplify",
    "simplify_relational",
    "simplify_boolean",
    "xreplace_one",
    "xreplace_transform",
];
struct Route<'a> {
    names: &'a HashMap<String, String>,
    pass: &'a str,
    location: &'a str,
}
impl VisitMut for Route<'_> {
    fn visit_macro_mut(&mut self, node: &mut syn::Macro) {
        let name = node.path.to_token_stream().to_string();
        // These standard expression macros do not synthesize calls. Their
        // tokens are opaque to syn; reject references to every routed name.
        assert!(
            ["vec", "matches", "format", "assert", "debug_assert"].contains(&name.as_str()),
            "{}: unsupported macro `{name}!` in traced method",
            self.location
        );
        if name == "vec" {
            // The comma-list grammar is unambiguous. Repeat syntax and other
            // macro grammars are opaque unless their tokens are route-free.
            if let Ok(mut elements) =
                Punctuated::<Expr, Token![,]>::parse_terminated.parse2(node.tokens.clone())
            {
                for expr in &mut elements {
                    self.visit_expr_mut(expr);
                }
                node.tokens = elements.to_token_stream();
                return;
            }
        }
        self.validate_macro_tokens(node.tokens.clone(), &name);
    }
    fn visit_item_mut(&mut self, item: &mut Item) {
        if matches!(item, Item::Use(_)) {
            self.validate_macro_tokens(item.to_token_stream(), "use");
        } else {
            visit_mut::visit_item_mut(self, item);
        }
    }
    fn visit_expr_path_mut(&mut self, node: &mut syn::ExprPath) {
        if (node.qself.is_some() || node.path.segments.len() > 1)
            && let Some(last) = node.path.segments.last()
            && self.routed(&last.ident.to_string())
        {
            panic!(
                "{}: unsupported qualified reference `{}` to routed method",
                self.location,
                node.to_token_stream()
            );
        }
        visit_mut::visit_expr_path_mut(self, node);
    }
    fn visit_expr_mut(&mut self, node: &mut Expr) {
        assert!(
            !matches!(node, Expr::Verbatim(_)),
            "{}: unparsed expression in traced method",
            self.location
        );
        visit_mut::visit_expr_mut(self, node);
        let Expr::MethodCall(call) = node else { return };
        let name = call.method.to_string();
        if !matches!(&*call.receiver,Expr::Path(p) if p.path.is_ident("self")) {
            // Reviewed opaque extension dispatch (not a Context method).
            let receiver = call.receiver.to_token_stream().to_string().replace(' ', "");
            if name == "simplify"
                && self.location == "simplify/pipeline.rs::simplify_guarded"
                && [
                    "crate::ext::family(h.family)",
                    "crate::ext::codegen_functions::rules()",
                ]
                .contains(&receiver.as_str())
            {
                return;
            }
            if name == "factor"
                && self.location == "simplify/bessel.rs::besselsimp"
                && receiver == "crate::ext::polys::polys()"
            {
                return;
            }
            assert!(
                !self.routed(&name),
                "{}: unsupported receiver for routed method `{name}`",
                self.location
            );
            return;
        }
        if name == "bu_rule" {
            // A remembered result would skip the steps that led to it.
            call.method = format_ident!("trace_bu");
            call.args = call.args.iter().skip(1).cloned().collect();
            return;
        }
        if name == "futrig_one_memo" {
            call.method = format_ident!("trace_futrig_one");
            return;
        }
        if let Some(new) = self.names.get(&name) {
            call.method = format_ident!("{new}");
            return;
        }
        if !OPAQUE.contains(&name.as_str()) {
            return;
        }
        assert!(
            !call.args.is_empty(),
            "{}: opaque rewrite {name} requires a first expression argument",
            self.location
        );
        let input = call.args.first().unwrap().clone();
        call.args[0] = syn::parse_quote!(&__trace_before);
        let body = call.clone();
        let pass = self.pass;
        let id = format!("{pass}.{name}");
        let arguments = body.args.to_token_stream().to_string();
        *node = syn::parse_quote!({
            let __trace_before: crate::Expr = (#input).clone();
            let __trace_after = #body;
            bela_result_traces::record_lazy(#pass, #id, &__trace_before, &__trace_after, || {
                vec![("callsite".into(), #arguments.into())]
            });
            __trace_after
        });
    }
}
impl Route<'_> {
    fn validate_macro_tokens(&self, tokens: proc_macro2::TokenStream, mac: &str) {
        use proc_macro2::TokenTree;
        for token in tokens {
            match token {
                TokenTree::Group(group) => self.validate_macro_tokens(group.stream(), mac),
                TokenTree::Ident(id) => assert!(
                    !self.routed(id.to_string().trim_start_matches("r#")),
                    "{}: routed call `{id}` hidden in `{mac}!`",
                    self.location
                ),
                _ => {}
            }
        }
    }
    fn routed(&self, name: &str) -> bool {
        ["futrig_one_memo", "bu_rule"].contains(&name)
            || self.names.contains_key(name)
            || OPAQUE.contains(&name)
    }
}
fn context_impl(item: &syn::ItemImpl) -> bool {
    matches!(&*item.self_ty,syn::Type::Path(p) if p.path.segments.last().is_some_and(|s|s.ident=="Context"))
}
fn impl_method(item: &ImplItem) -> &syn::ImplItemFn {
    let ImplItem::Fn(f) = item else {
        panic!(
            "unsupported item in traced Context impl: {}",
            item.to_token_stream()
        );
    };
    f
}
fn check_impl(i: &syn::ItemImpl) {
    assert!(
        i.trait_.is_some() && i.generics.params.is_empty() && i.attrs.is_empty(),
        "unsupported Context impl header: {}",
        i.self_ty.to_token_stream()
    );
}
fn rewrite_input<'a>(f: &'a syn::ImplItemFn, location: &str) -> &'a syn::Ident {
    let ret = f.sig.output.to_token_stream().to_string().replace(' ', "");
    assert!(
        ret == "->Result<Expr>" || ret == "->Expr",
        "{location}: unsupported rewrite return type {ret}"
    );
    f.sig.inputs.iter().find_map(|arg| match arg {
        FnArg::Typed(a) if matches!(&*a.ty,syn::Type::Reference(r) if r.mutability.is_none() && matches!(&*r.elem,syn::Type::Path(p) if p.path.is_ident("Expr"))) => {
            let Pat::Ident(p) = &*a.pat else { panic!("{location}: rewrite input must have an identifier pattern"); };
            Some(&p.ident)
        }
        _ => None,
    }).unwrap_or_else(|| panic!("{location}: rewrite requires an &Expr input"))
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let root = PathBuf::from("src");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let parsed: Vec<_> = FILES
        .iter()
        .map(|file| {
            println!("cargo:rerun-if-changed=src/{file}");
            (
                *file,
                syn::parse_file(&fs::read_to_string(root.join(file)).unwrap()).unwrap(),
            )
        })
        .collect();
    let mut names = HashMap::new();
    for (path, file) in &parsed {
        let before = names.len();
        for item in &file.items {
            if let Item::Impl(i) = item {
                if !context_impl(i) {
                    continue;
                }
                check_impl(i);
                for method in &i.items {
                    let f = impl_method(method);
                    let n = f.sig.ident.to_string();
                    assert!(
                        names.insert(n.clone(), format!("trace_{n}")).is_none(),
                        "{path}: duplicate routed method {n}"
                    );
                }
            }
            if let Item::Macro(mac) = item {
                assert!(
                    mac.mac.path.is_ident("include")
                        && mac.mac.tokens.to_string().contains("/trace_")
                        || mac.mac.path.is_ident("thread_local"),
                    "{path}: unsupported module macro {}",
                    mac.mac.path.to_token_stream()
                );
            }
        }
        assert!(
            names.len() > before,
            "{path}: no transformable Context methods"
        );
    }
    names.insert("simplify".into(), "trace_simplify_nested".into());
    names.insert("trigsimp_opts".into(), "trace_trigsimp_run".into());
    names.insert("trigsimp".into(), "trace_trigsimp_run".into());
    let mut exports = quote!();
    for (index, (path, file)) in parsed.iter().enumerate() {
        let pass = if path.starts_with("fu") {
            "fu"
        } else if path.starts_with("trigsimp") {
            "trigsimp"
        } else {
            "simplify"
        };
        let module = path.trim_end_matches(".rs").replace('/', "::");
        let module: syn::Path = syn::parse_str(&format!("crate::{module}")).unwrap();
        let mut generated = quote!();
        for (j, item) in file.items.iter().enumerate() {
            let Item::Impl(i) = item else { continue };
            if !context_impl(i) {
                continue;
            }
            let trait_name = format_ident!("RecordedMethods{index}_{j}");
            let mut signatures = quote!();
            let mut methods = quote!();
            for item in &i.items {
                let original = impl_method(item);
                let mut f = original.clone();
                let name = f.sig.ident.to_string();
                f.sig.ident = format_ident!("{}", names[&name]);
                let location = format!("{path}::{name}");
                let mut route = Route {
                    names: &names,
                    pass,
                    location: &location,
                };
                route.visit_block_mut(&mut f.block);
                let rewrite = (name != "tr2i_ok"
                    && name.starts_with("tr")
                    && name.as_bytes().get(2).is_some_and(u8::is_ascii_digit))
                    || [
                        "trmorrie",
                        "trpower",
                        "sincos_to_sum",
                        "fu",
                        "fu_",
                        "fu_with",
                        "fu_rule",
                        "fu_rule_first",
                        "fu_normal",
                        "fu_factor",
                        "trigsimp_run",
                        "trigsimp_",
                        "futrig",
                        "exptrigsimp",
                        "simplify_guarded",
                        "simplify_done",
                        "collect_abs",
                        "inversecombine",
                        "besselsimp",
                        "exptrigsimp_",
                        "trigsimp_for_simplify",
                    ]
                    .contains(&name.as_str());
                if rewrite {
                    let input = rewrite_input(&f, &location).clone();
                    let block = f.block.clone();
                    let id = if name.starts_with("tr")
                        && name.as_bytes().get(2).is_some_and(u8::is_ascii_digit)
                    {
                        format!("fu.TR{}", &name[2..])
                    } else {
                        match name.as_str() {
                            "fu" => "fu.result".into(),
                            "trigsimp_run" => "trigsimp.result".into(),
                            "simplify_guarded" => "simplify.result".into(),
                            "trmorrie" => "fu.TRmorrie".into(),
                            "trpower" => "fu.TRpower".into(),
                            _ => format!("{pass}.{name}"),
                        }
                    };
                    let mut params = quote!();
                    for a in f.sig.inputs.iter().skip(1) {
                        if let FnArg::Typed(a) = a {
                            if let Pat::Ident(p) = &*a.pat {
                                let ty = a.ty.to_token_stream().to_string();
                                if ["bool", "i64", "& str"].contains(&ty.as_str()) {
                                    let n = &p.ident;
                                    let label = n.to_string();
                                    params.extend(quote! {(#label.into(),format!("{:?}",#n)),});
                                }
                            }
                        }
                    }
                    f.block = syn::parse_quote!({
                        let __trace_before: crate::Expr = #input.clone();
                        let __trace_after = (|| #block)();
                        bela_result_traces::record_lazy(#pass, #id, &__trace_before, &__trace_after, || {
                            vec![#params]
                        });
                        __trace_after
                    });
                }
                let mut sig = f.sig.clone();
                for a in &mut sig.inputs {
                    if let FnArg::Typed(a) = a {
                        if let Pat::Ident(p) = &mut *a.pat {
                            p.mutability = None;
                        }
                    }
                }
                signatures.extend(quote! {#sig;});
                methods.extend(quote! {#f});
            }
            if signatures.is_empty() {
                continue;
            }
            generated.extend(quote!{#[allow(dead_code,private_interfaces)] pub(crate) trait #trait_name {#signatures} #[allow(dead_code,private_interfaces)] impl #trait_name for crate::Context {#methods}});
            exports.extend(quote! {#[allow(unused_imports)] pub(crate) use #module::#trait_name;});
        }
        fs::write(out.join(format!("trace_{index}.rs")), generated.to_string()).unwrap();
    }
    fs::write(out.join("trace_dispatch.rs"), exports.to_string()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "routed call `tr2` hidden in `matches!`")]
    fn rejects_calls_hidden_in_macro_tokens() {
        let names = HashMap::from([("tr2".into(), "trace_tr2".into())]);
        let mut route = Route {
            names: &names,
            pass: "fu",
            location: "fixture::rule",
        };
        route.visit_expr_mut(&mut syn::parse_quote!(matches!(self.tr2(e), Ok(_))));
    }

    #[test]
    #[should_panic(expected = "unsupported rewrite return type")]
    fn rejects_rule_whose_signature_changed() {
        rewrite_input(
            &syn::parse_quote!(
                fn tr2(&self, e: &Expr) -> Option<Expr> {
                    None
                }
            ),
            "fixture::tr2",
        );
    }

    #[test]
    #[should_panic(expected = "unsupported item in traced Context impl")]
    fn rejects_macro_generated_impl_items() {
        impl_method(&syn::parse_quote!(make_rule!();));
    }
}
