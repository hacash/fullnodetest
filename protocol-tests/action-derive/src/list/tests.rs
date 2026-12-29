use super::*;

fn expand(input: &str) -> Result<String, String> {
    let parsed = syn::parse_str::<ListInput>(input).map_err(|e| e.to_string())?;
    expand_baseline(parsed)
        .map(|t| t.to_string())
        .map_err(|e| e.to_string())
}

fn sample() -> String {
    "base: base, field: field, sys: sys, enum: Action, items: {
        action Pay,
        fn HostFn: exec::host_fn_exec,
        ast AstSelect,
        ast AstIf,
    }"
    .to_owned()
}

#[test]
fn full_invocation_carries_the_pinned_machinery() {
    let out = expand(&sample()).expect("expands");
    assert!(out.contains("__hac_kinds_unique"), "const-eval kind check");
    assert!(out.contains("pub enum Action"), "generated enum");
    assert!(
        out.contains("depth + 1"),
        "children decode one level deeper"
    );
    assert!(out.contains("nesting exceeds"), "depth guard");
    assert!(out.contains("AstSelect"), "container struct generated");
    assert!(!out.contains("HOST_ACTIONS"));
    assert!(!out.contains("fn host_fn ("));
}

#[test]
fn only_opted_in_nodes_generate_host_entries() {
    let with_host = format!("host: true, {}", sample());
    let node = expand(&with_host).unwrap();
    assert!(node.contains("HOST_ACTIONS") && node.contains("fn host_fn ("));
    let sdk = expand(&format!("profile: sdk, {with_host}")).unwrap();
    assert!(!sdk.contains("HOST_ACTIONS") && !sdk.contains("fn host_fn ("));
}

#[test]
fn container_via_action_mode_is_refused() {
    let err = expand("base: base, field: field, enum: E, items: { action AstSelect }").unwrap_err();
    assert!(err.contains("ast AstSelect"), "{err}");
}

#[test]
fn ast_if_without_ast_select_is_refused() {
    let err = expand("base: base, field: field, enum: E, items: { ast AstIf }").unwrap_err();
    assert!(err.contains("ast AstSelect item"), "{err}");
}

#[test]
fn duplicate_items_are_refused() {
    let err =
        expand("base: base, field: field, enum: E, items: { action T, action T }").unwrap_err();
    assert!(err.contains("more than once"), "{err}");
}

#[test]
fn non_ast_containers_are_refused() {
    let err = expand("base: base, field: field, enum: E, items: { ast Weird }").unwrap_err();
    assert!(err.contains("AstSelect and AstIf only"), "{err}");
}

#[test]
fn enum_keyword_key_parses() {
    // `enum:` is a reserved keyword; the parser must accept it as a key.
    let out = expand(&sample()).expect("expands");
    assert!(out.contains("__hac_kinds_unique"));
}

#[test]
fn leaf_binds_each_wire_action_once() {
    let group = "base: base, field: field, enum: E, grouped_items: {
        action Outer = types::Outer scope = AST,
        action Inner = types::Inner scope = CALL_ONLY,
    }";
    let mapping = "extended: { Outer = run_outer }, exec: { Inner = run_inner }";
    let node = expand(&format!("{group}, {mapping}, host: true")).unwrap();
    assert!(node.contains("run_outer") && node.contains("run_inner"));
    let sdk = expand(&format!("{group}, profile: sdk")).unwrap();
    assert!(!sdk.contains("ActionDispatch") && !sdk.contains("run_outer"));
    let duplicate = expand(&format!(
        "{group}, {mapping}, extended: {{ Outer = another }}"
    ))
    .unwrap_err();
    assert!(duplicate.contains("no existing binding"), "{duplicate}");
    let unknown = expand(&format!("{group}, exec: {{ Missing = another }}")).unwrap_err();
    assert!(unknown.contains("unlisted action"), "{unknown}");
}
