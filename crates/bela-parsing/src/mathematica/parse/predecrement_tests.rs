use super::*;

fn parse(text: &str) -> Tok {
    fullformlist(super::super::tokenize(text).unwrap()).unwrap()
}

#[test]
fn prefix_decrement_is_its_documented_fullform() {
    crate::test_support::install_subsystems();
    for (short, full) in [
        ("--x", "PreDecrement[x]"),
        ("--0", "PreDecrement[0]"),
        ("--1", "PreDecrement[1]"),
        ("z - --x", "z - PreDecrement[x]"),
        ("--x^2", "PreDecrement[x]^2"),
        ("--(x^2)", "PreDecrement[x^2]"),
        ("--x!", "Factorial[PreDecrement[x]]"),
        ("--x--", "PreDecrement[Decrement[x]]"),
        ("----x^2", "PreDecrement[PreDecrement[x]]^2"),
        ("--f[x]", "PreDecrement[f[x]]"),
        ("--f'[x]", "Derivative[1][PreDecrement[f]][x]"),
        ("--f'[x]--", "Decrement[Derivative[1][PreDecrement[f]][x]]"),
        ("-- -x y", "PreDecrement[-x]*y"),
    ] {
        assert_eq!(parse(short), parse(full), "{short}");
    }
}

#[test]
fn postfix_role_and_existing_prefix_aliases_stay_intact() {
    crate::test_support::install_subsystems();
    for (short, full) in [
        ("x! -- y", "Decrement[Factorial[x]]*y"),
        ("!x! -- y", "Not[Decrement[Factorial[x]]*y]"),
        ("x!!--", "Decrement[Factorial2[x]]"),
        ("x---y", "Decrement[x]-y"),
        ("!x!", "Not[Factorial[x]]"),
        ("- -x", "Times[-1,Times[-1,x]]"),
    ] {
        assert_eq!(parse(short), parse(full), "{short}");
    }
}
