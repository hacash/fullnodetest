#![cfg(test)]

//! Diagnostic probes use the parser stage that owns each error. Incomplete
//! token streams are deliberate: a full build can reject them in a pre-scan.
use super::state::ParseState;
pub(super) fn session(source: &str, policy: &chain_policy::ChainPolicy) -> ParseState {
    let (tokens, spans) = crate::lang::Tokenizer::new(source.as_bytes(), policy.clone())
        .parse_with_spans()
        .unwrap();
    ParseState::with_spans(tokens, spans, Some("probe.fitsh".into()))
}
#[track_caller]
pub(super) fn reject<T>(result: sys::Ret<T>, needle: &str) {
    let err = result
        .err()
        .unwrap_or_else(|| panic!("accepted input, expected {needle:?}"));
    assert!(
        err.to_string().contains(needle),
        "expected {needle:?}, received {err}"
    );
}

#[test]
fn diagnose_parser_cursor() {
    let s = session("function", &crate::test_address_policy());
    assert!(
        s.err_here("bad name")
            .to_string()
            .contains("probe.fitsh:1:1: bad name")
    );
    assert!(
        s.expected_ident_error("function name")
            .to_string()
            .contains("reserved keyword 'function'")
    );
    assert!(
        session("1", &crate::test_address_policy())
            .expected_ident_error("library name")
            .to_string()
            .contains("expected library name but got")
    );
    reject(
        ParseState::new(vec![]).eat_partition('('),
        "expected '(' but got EOF",
    );
    reject(
        session("1", &crate::test_address_policy()).eat_partition('('),
        "expected '(' but got",
    );
}

#[test]
fn diagnose_kernel_prescan() {
    for (item, needle) in [
        ("k(1)", "expected parameter name"),
        ("k(x bytes)", "expected ':' after parameter 'x'"),
        ("k(x:u8)", "parameter 'x' type must be bytes"),
        ("k(", "args list not closed"),
        ("k() {", "body braces not closed"),
    ] {
        reject(
            super::collect_calc_requests(
                &format!("contract D {{ function rv64im {item}"),
                &crate::test_address_policy(),
            ),
            needle,
        );
    }
}

#[test]
fn diagnose_unit_scans() {
    let s = session("function f() { return 1", &crate::test_address_policy());
    reject(
        super::scan_unit_functions(&s.tokens, &s.spans, None),
        "function 'f' body braces not closed",
    );
    reject(
        super::collect_bodyless_functions(
            "contract D { function f() {",
            &crate::test_address_policy(),
        ),
        "function 'f' body braces not closed",
    );
    reject(
        super::parse_top::parse_top_level(
            &mut session(
                "struct P {x:u8} struct P {x:u8} contract D {}",
                &crate::test_address_policy(),
            ),
            &crate::test_address_policy(),
        ),
        "duplicate struct 'P'",
    );
    // A full build rejects this in the block schema pass. Exercise the
    // standalone declaration checker with both scopes populated as well.
    let nested = session(
        "struct P {x:u8} contract D { struct P {x:u8} }",
        &crate::test_address_policy(),
    );
    let scan = super::collect::scan_unit_structs(&nested.tokens).unwrap();
    reject(
        super::collect::check_struct_shadow(&scan.file_decls, &scan.block_decls[0]),
        "struct 'P' is already declared at file level",
    );
    reject(
        super::parse_top::parse_top_level(
            &mut session(
                "struct P {x:u8} contract D { struct P {x:u8} }",
                &crate::test_address_policy(),
            ),
            &crate::test_address_policy(),
        ),
        "struct 'P' is already declared at file level",
    );
}

#[test]
fn diagnose_external_headers() {
    for (text, needle) in [
        ("contract Other {}", "header file declares contract 'Other'"),
        ("contract {}", "header file has no contract name"),
        ("contract D { inherit [A] }", "must not declare inherit"),
        (
            "contract D { function f() {} function f() {} }",
            "declares function 'f' more than once",
        ),
    ] {
        reject(
            super::scan_header_signatures(text, "D", "D.fitsh", &crate::test_address_policy()),
            needle,
        );
    }
    let heads = ["A", "B"].map(|name| super::state::ExternalHeader {
        name: name.into(),
        file: format!("{name}.fitsh"),
        text: format!(
            "contract {name} {{ library [{}] }}",
            if name == "A" { "B" } else { "A" }
        ),
    });
    reject(
        super::collect::build_header_tables(&heads, &crate::test_address_policy()),
        "header files form a cycle",
    );
}

#[test]
fn diagnose_macro_delimiters() {
    for (source, needle) in [
        ("macro m([)", "mismatched delimiter in macro invocation"),
        ("macro m(", "unterminated macro invocation 'm'"),
    ] {
        let s = session(source, &crate::test_address_policy());
        reject(
            super::macro_expand::expand_macros_with_spans(s.tokens, &s.spans, &[], &[]),
            needle,
        );
    }
}

#[test]
fn diagnose_missing_test_spans() {
    let source = "contract D {} debug example { return 1 }";
    let mut s = ParseState::new(session(source, &crate::test_address_policy()).tokens);
    super::parse_top::parse_top_level(&mut s, &crate::test_address_policy()).unwrap();
    reject(
        super::debug_section::extract_top_level_tests(source, &s, &crate::test_address_policy()),
        "debug section 'example': span table missing",
    );
}

#[test]
fn diagnose_library_table_overflow() {
    let bindings = (0..=u8::MAX)
        .map(|i| {
            (
                format!("L{i}"),
                super::tests_common::readable_addr(1u8, i).0,
            )
        })
        .collect::<Vec<_>>();
    let calls = bindings
        .iter()
        .enumerate()
        .map(|(i, (name, addr))| super::call_body::CallBodyLib {
            name: name.clone(),
            slot: i as u8,
            addr: Some(*addr),
        })
        .collect::<Vec<_>>();
    reject(
        super::call_body::compile_call_body(
            &[],
            &[],
            &calls,
            &[],
            None,
            &crate::test_address_policy(),
        ),
        "too many call-body libs: max 255",
    );
    reject(
        super::compile_body::compile_body(
            session("return 1", &crate::test_address_policy()).tokens,
            vec![],
            &bindings,
            &[],
            false,
            &crate::test_address_policy(),
        ),
        "too many contract libs: max 255",
    );
}

#[test]
fn diagnose_kernel_sizes() {
    use super::kernel::*;
    let build = |meta: &Rv64imBodyMeta| {
        compile_rv64im_body_kernel(
            "k",
            session("return data", &crate::test_address_policy()).tokens,
            Some("data"),
            &[],
            &[],
            &[],
            meta,
            &format_space_cap(),
            &crate::test_address_policy(),
        )
    };
    reject(
        build(&Rv64imBodyMeta {
            mem_kib: 1,
            ..Default::default()
        }),
        "mem_kib 1 leaves no arena room",
    );
    let mut bytes = build(&Default::default()).unwrap();
    decode_container(&bytes).unwrap();
    bytes.push(0);
    reject(decode_container(&bytes), "calc container trailing bytes");
}

#[test]
fn diagnose_inconsistent_lockscript_relocation() {
    use super::compiler::build_lockscript_burn_plan;
    use super::state::BurnSources;
    let mut s = session(
        "lockscript wallet { const X:u64=1 function spend() { var g $20 = X end } }",
        &crate::test_address_policy(),
    );
    super::parse_top::parse_top_level(&mut s, &crate::test_address_policy()).unwrap();
    let mut sources = BurnSources {
        lockscript_records: s.lockscript_burn_records,
        const_declared_tys: s.const_declared_tys,
        unclaimed: s.unclaimed,
        ..Default::default()
    };
    let template = &s.all_lockscripts[0];
    build_lockscript_burn_plan(template, &sources).unwrap();
    let mut invalid = template.clone();
    invalid.leaves[0].lockbox = vec![crate::Bytecode::PBUF as u8];
    reject(
        build_lockscript_burn_plan(&invalid, &sources),
        "bytecode does not decode",
    );
    let mut malformed = sources.clone();
    malformed.lockscript_records[0].2.regions[0].end = template.leaves[0].lockbox.len() + 1;
    reject(
        build_lockscript_burn_plan(template, &malformed),
        "table geometry invalid",
    );
    let mut orphan = sources.clone();
    orphan.lockscript_records[0].1 = 1;
    reject(
        build_lockscript_burn_plan(template, &orphan),
        "leaf record 1 has no leaf",
    );
    *sources.lockscript_records[0]
        .2
        .ref_counts
        .get_mut("X")
        .unwrap() += 1;
    reject(
        build_lockscript_burn_plan(template, &sources),
        "reference-count reconciliation failed",
    );
}
