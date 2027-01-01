use super::{check_deploy_site_arity, collect_main_points};
use crate::vm::lang::Tokenizer;

#[test]
fn only_enclosing_commas_separate_maincall_arguments() {
    for (source, count) in [
        ("main.tx()", 0),
        ("main.tx(nil)", 1),
        ("main.tx(1, 2)", 2),
        ("main.tx([1,2])", 1),
        ("main.tx(tuple {1,2})", 1),
        ("main.tx(map {0: 1, 1: 2})", 1),
        ("main.tx(c as map<u8, u64>, a < b)", 2),
        ("main.tx(helper([1, 2], 3), Pair { a: 1, b: 2 }, x[0])", 3),
        ("main.tx([1,2], tuple {1,2}, map {0: 1, 1: 2},)", 3),
    ] {
        let (tokens, spans) = Tokenizer::new(source.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let sites = collect_main_points(&tokens, &spans).unwrap();
        assert_eq!(sites.len(), 1, "{source}");
        assert_eq!(sites[0].args.len(), count, "{source}");
    }
}

#[test]
fn deploy_arity_keeps_composite_constructor_together() {
    for (source, ok) in [
        ("test.deploy(A, [1,2])", true),
        ("test.deploy(A, tuple {1,2})", true),
        ("test.deploy(A, map {0: 1, 1: 2})", true),
        ("test.deploy(A, [1,2], 3)", false),
    ] {
        let (tokens, spans) = Tokenizer::new(source.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        assert_eq!(
            check_deploy_site_arity(&tokens, &spans).is_ok(),
            ok,
            "{source}"
        );
    }
}
