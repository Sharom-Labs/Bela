use super::*;
#[test]
fn native_function_slots_and_named_signature() {
    crate::test_support::install_subsystems();
    let context = Context::new();
    for source in ["Function[#1+#2]", "Function[{x,y},x+y]"] {
        let expression = parse_expr(&context, source).unwrap();
        assert_eq!(context.lambda_variables(&expression).unwrap().len(), 2);
        assert_eq!(
            context
                .lambda_call(&expression, &[context.integer(2), context.integer(3)])
                .unwrap(),
            context.integer(5)
        );
    }
}
