use super::options_schema::*;

#[test]
fn every_option_has_one_dependency_order_position() {
    assert_eq!(order().len(), OPTIONS.len());
    let mut names = order().to_vec();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), OPTIONS.len());
    for spec in OPTIONS {
        let position = order().iter().position(|n| *n == spec.name).unwrap();
        for dependency in spec.after {
            assert!(order().iter().position(|n| n == dependency).unwrap() < position);
        }
    }
}

#[test]
fn string_parsers_preserve_the_binding_grammar() {
    assert_eq!(float_name("RR_80", ["R", "RR"]), Some(Some("80")));
    assert_eq!(float_name("RR_", ["R", "RR"]), None);
    assert_eq!(float_name("RR_８０", ["R", "RR"]), None);
    assert_eq!(
        composite_name("QQ[x,y]", &["QQ"], '[', ']'),
        Some(("QQ", "x,y"))
    );
    assert_eq!(composite_name("QQ[]", &["QQ"], '[', ']'), None);
    assert_eq!(wrt_split("x, y z"), vec!["x", "y", "z"]);
    assert_eq!(
        composite_parts("ZZ[x][sin(y),z]"),
        Some(("ZZ[x]", vec!["sin(y)".into(), "z".into()], false))
    );
    assert_eq!(
        composite_parts("QQ(x,y)"),
        Some(("QQ", vec!["x".into(), "y".into()], true))
    );
    assert!(composite_parts("not_a_domain").is_none());
}

#[test]
fn generator_order_keys_preserve_suffixes_and_wrt_priority() {
    assert!(order_key("x2", &[], &[]) < order_key("x10", &[], &[]));
    assert_eq!(order_key("x12\ny3", &[], &[]), order_key("x12", &[], &[]));
    assert!(order_key("y", &["y".into()], &[]) < order_key("x", &["y".into()], &[]));
}
