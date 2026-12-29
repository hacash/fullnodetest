#![cfg(feature = "simulation")]
#![forbid(unsafe_code)]

//! Run one typed shift through HVM and each RV64 lowering mode. Comparing
//! byte strings also checks the width of the result, including leading zeros.
use devchain::sim::simchain::{SimChain, SimProfile};
use field::Address;
use fitsh_compiler::fitshc::{CompiledCode, compile_body};
use fitsh_compiler::ir::rv64::{ARENA_SIZE, Rv64Mode, lower_body_mode_arena};
use fitsh_compiler::lang::Tokenizer;
use fitsh_compiler::{Bytecode, ItrErrCode, Value, ValueTy};
use rv64::{CalcAbortKind, CalcFnObj, CalcHostConfig, CalcRunLimits};
use vmwire::rt::calc::{CALC_PROFILE_RV64IM, CALC_PROFILE_RV64IMC, SpaceCap};

fn check(body: &str, input: [u8; 2], expected: Option<&[u8]>) {
    let tokens = Tokenizer::new(body.as_bytes(), test_address_policy())
        .parse()
        .unwrap();
    let params = vec![("data".to_owned(), ValueTy::Bytes)];
    let (ir, compiled, _) =
        compile_body(tokens, params, &[], &[], false, &test_address_policy()).unwrap();
    let CompiledCode::Bytecode(bytes) = compiled else {
        panic!("missing HVM body");
    };
    let mut code = vec![Bytecode::PBUF as u8, 2];
    code.extend(input);
    code.extend(bytes);
    let chain = SimChain::new(SimProfile::for_chain(
        devchain::DEV_CHAIN_ID,
        devchain::devcons::mint_params(),
        devchain::param_table(),
        [72, 56, 99],
        test_address_policy(),
    ))
    .unwrap();
    let hvm = chain.run_view(code.into(), Address::default());
    match expected {
        Some(want) => assert_eq!(hvm.unwrap(), Value::Bytes(want.to_vec()), "{body}"),
        None => assert_eq!(
            hvm.unwrap_err().code,
            ItrErrCode::Arithmetic.sys_code(),
            "{body}"
        ),
    }

    let cap = SpaceCap::new(0);
    for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
        let profile = match mode {
            Rv64Mode::Im => CALC_PROFILE_RV64IM,
            _ => CALC_PROFILE_RV64IMC,
        };
        let lowered = lower_body_mode_arena(&ir, true, mode, ARENA_SIZE, &test_address_policy())
            .unwrap_or_else(|e| panic!("{mode:?} {body}: {e}"));
        let image = lowered
            .pack_segments_profile(&cap, 64, 2, 16, profile)
            .unwrap();
        let kernel = CalcFnObj::build(image, &cap, CalcHostConfig::new()).unwrap();
        assert_eq!(
            kernel.aot_mounted(),
            cfg!(all(target_arch = "x86_64", not(feature = "close-rv64-aot")))
        );
        let exec = kernel.run(
            &input,
            CalcRunLimits {
                cycles: 1_000_000,
                resource: -1,
                deadline: None,
            },
        );
        match expected {
            Some(want) => assert_eq!(exec.result, Ok(want.to_vec()), "{mode:?}: {body}"),
            None => {
                assert_eq!(exec.result, Err(CalcAbortKind::Trap), "{mode:?}: {body}");
                assert_eq!(exec.exit_code, 90, "{mode:?}: {body}");
            }
        }
    }
}

#[test]
fn typed_literal_and_variable_shifts_agree() {
    for expr in [
        "129u8 << 1u16",
        "byte(data, 0) << 1u16",
        "129u8 << (byte(data, 1) as u16)",
        "byte(data, 0) << (byte(data, 1) as u128)",
    ] {
        check(&format!("return ({expr}) as bytes"), [129, 1], Some(&[2]));
    }
    check("return (1 << 10) as bytes", [0, 0], Some(&[4, 0]));
}

#[test]
fn shifts_keep_the_left_width_in_all_backends() {
    for bits in [8usize, 16, 32, 64, 128] {
        let prefix =
            format!("var x = (byte(data, 0) as u{bits})\nvar n = (byte(data, 1) as u128)\n");
        let left = format!("{prefix}return (x << n) as bytes");
        let right = format!("{prefix}return (x >> n) as bytes");
        let mut top = vec![0; bits / 8];
        top[0] = 0x80;
        check(&left, [255, bits as u8 - 1], Some(&top));
        let mut low = vec![0; bits / 8];
        *low.last_mut().unwrap() = 1;
        check(&right, [128, 7], Some(&low));
        check(&left, [0, bits as u8], None);
        check(&right, [255, bits as u8], None);
    }
}

#[test]
fn a_large_count_is_checked_before_narrowing() {
    for op in ["<<", ">>"] {
        let body = format!(
            "var n = 18446744073709551616u128 + (byte(data, 1) as u128)\nreturn (byte(data, 0) {op} n) as bytes"
        );
        check(&body, [42, 1], None);
    }
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
