use super::*;

fn expand_struct(args: &str, item: &str) -> Result<String, String> {
    let args = syn::parse_str::<proc_macro2::TokenStream>(args).map_err(|e| e.to_string())?;
    let item = syn::parse_str::<ItemStruct>(item).map_err(|e| e.to_string())?;
    expand_action(args, item)
        .map(|t| t.to_string())
        .map_err(|e| e.to_string())
}

#[test]
fn generates_the_pinned_impls() {
    let out = expand_struct(
        "kind = 1, tx_min = 2, scope = CALL, transfer = (to = to, payload = Hac(hacash))",
        "pub struct T { pub to: u8, pub hacash: u16 }",
    )
    .expect("expands");
    for marker in [
        ":: field :: Encode for T",
        ":: field :: Decode < :: base :: DecodeContext < '_ >> for T",
        ":: base :: action :: ActionWire for T",
        ":: base :: action :: ActionConf for T",
        ":: base :: action :: ActionDescribe for T",
        "declared_intent",
        "u16 :: to_be_bytes",
    ] {
        assert!(out.contains(marker), "missing {marker} in:\n{out}");
    }
    // No ActionExec without an exec binding.
    assert!(!out.contains("ActionExec"), "exec impl only on request");
}

#[test]
fn required_keys_and_unknown_keys_are_policed() {
    let err = expand_struct("tx_min = 1, scope = TOP", "struct T { n: u8 }").unwrap_err();
    assert!(err.contains("requires kind"), "{err}");
    let err = expand_struct("kind = 1, scope = TOP", "struct T { n: u8 }").unwrap_err();
    assert!(err.contains("requires tx_min"), "{err}");
    let err = expand_struct("kind = 1, tx_min = 1", "struct T { n: u8 }").unwrap_err();
    assert!(err.contains("requires scope"), "{err}");
    let err = expand_struct(
        "kind = 1, tx_min = 1, scope = TOP, bogus = 1",
        "struct T { n: u8 }",
    )
    .unwrap_err();
    assert!(err.contains("unsupported"), "{err}");
}

#[test]
fn nested_key_points_at_the_list_macro() {
    let err = expand_struct(
        "kind = 1, tx_min = 1, scope = TOP, nested = (1, n)",
        "struct T { n: u8 }",
    )
    .unwrap_err();
    assert!(err.contains("baseline_types"), "{err}");
}

#[test]
fn kind_must_fit_u16_and_not_be_zero() {
    let err = expand_struct("kind = 0, tx_min = 1, scope = TOP", "struct T { n: u8 }").unwrap_err();
    assert!(err.contains("1..=65535"), "{err}");
    let err = expand_struct(
        "kind = 70000, tx_min = 1, scope = TOP",
        "struct T { n: u8 }",
    )
    .unwrap_err();
    assert!(err.contains("1..=65535"), "{err}");
}

#[test]
fn exec_binding_generates_gated_impl() {
    let out = expand_struct(
        "kind = 3, tx_min = 1, scope = TOP, ctor = none, exec(ledger = run_l)",
        "struct T { n: u8 }",
    )
    .expect("expands");
    assert!(out.contains("# [cfg (feature = \"execute\")]"), "{out}");
    assert!(
        out.contains(":: base :: action :: ActionExec for T"),
        "{out}"
    );
    assert!(out.contains("(run_l) (self , ctx)"), "{out}");
}
