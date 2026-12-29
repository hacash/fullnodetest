//! Shared ABI for two unrelated HVM networks. The wire bytes do not contain
//! either identity, so pin the expected version outside the contract.
pub use fitsh_compiler::{
    fitshc::{compile_for, deploy_for},
    lang::bytecode_for,
};
#[cfg(feature = "review")]
pub use hacash_sdk::vm::code_for;
use vmwire::catalog::{HostBinding, HostInterface, HostVersion};
use vmwire::rt::ValueTy;
pub const VERSION: HostVersion = HostVersion {
    chain_id: 7717,
    revision: 1,
};
pub const SECOND: HostVersion = HostVersion {
    chain_id: 8828,
    revision: 2,
};
pub const HEIGHT: HostBinding =
    HostBinding::typed(0x07fe, "ChainHeight", "chain_height", &[], ValueTy::U64);
pub const ROUND: HostBinding =
    HostBinding::typed(0x07fe, "Round", "round_number", &[], ValueTy::U64);
pub const SCORE: HostBinding = HostBinding::typed(
    0x06fe,
    "Score",
    "score",
    &[ValueTy::U16, ValueTy::U8],
    ValueTy::U64,
);

pub fn first() -> HostInterface {
    HostInterface::declare(VERSION, &[HEIGHT]).unwrap()
}
pub fn second() -> HostInterface {
    HostInterface::declare(SECOND, &[ROUND, SCORE]).unwrap()
}
pub fn policy() -> chain_policy::ChainPolicy {
    vmwire::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
#[cfg(feature = "execute")]
pub mod live;

#[cfg(test)]
mod tests {
    use super::*;
    use field::Encode;
    use fitsh_compiler::fitshc::{check_deployment, compile};
    const CONTRACT: &str = "pragma fitsh 1.0.0\ncontract Probe { function external current() -> u64 { return chain_height() } }";

    #[test]
    fn offline_compiler_and_deployment() {
        let code = bytecode_for("return chain_height()", &policy(), first(), VERSION).unwrap();
        assert_eq!(code, [7, 254, 238]);
        assert_eq!(first().catalog().find_kind("ChainHeight"), Some(0x07fe));
        assert!(bytecode_for("return block_height()", &policy(), first(), VERSION).is_err());
        assert!(bytecode_for("return chain_height()", &policy(), first(), SECOND).is_err());
        assert!(bytecode_for("return score(2)", &policy(), second(), SECOND).is_err());
        let contract = compile_for(CONTRACT, &policy(), first(), VERSION)
            .unwrap()
            .0
            .into_sto();
        check_deployment(&contract, first(), VERSION).unwrap();
        let main_src = CONTRACT.replace("chain_height()", "block_height()");
        let deploy = |src, expected| {
            deploy_for(
                src,
                &policy(),
                first(),
                expected,
                field::Amount::default(),
                17,
                vec![1, 2],
            )
        };
        let payload = deploy(CONTRACT, VERSION).unwrap();
        assert_eq!(payload.nonce.uint(), 17);
        assert_eq!(payload.construct_argv.as_slice(), &[1, 2]);
        assert_eq!(payload.contract.encode(), contract.encode());
        assert!(deploy(&main_src, VERSION).is_err());
        assert!(deploy(CONTRACT, SECOND).is_err());
        let standard = compile(&main_src, &policy()).unwrap().0.into_sto();
        let main = vmwire::catalog::MAINNET;
        assert_eq!(
            standard.encode(),
            compile_for(&main_src, &policy(), HostInterface::mainnet(), main)
                .unwrap()
                .0
                .into_sto()
                .encode()
        );
        assert!(check_deployment(&standard, first(), VERSION).is_err());
        assert!(check_deployment(&contract, second(), VERSION).is_err());
        assert!(compile_for(&main_src, &policy(), first(), VERSION).is_err());
        let raw = "pragma fitsh 1.0.0\ncontract Probe { function bytecode raw() { 0x0701ee } }";
        assert!(compile_for(raw, &policy(), first(), VERSION).is_err());
        let text = fitsh_view::rt::disassemble_bytecode_for(&code, first()).unwrap();
        assert!(text.contains("chain_height"));
        assert_eq!(
            fitsh_view::rt::assemble_bytecode_for(&text, first()).unwrap(),
            code
        );
        assert!(fitsh_view::rt::assemble_bytecode_for(&text, second()).is_err());
        assert!(HostInterface::declare(VERSION, &[HEIGHT, ROUND]).is_err());
        assert!(HostInterface::declare(VERSION, &[HEIGHT, HEIGHT]).is_err());
    }

    #[cfg(feature = "review")]
    #[test]
    fn offline_review_and_ir() {
        let review = |hosts: HostInterface, hex, ty, fmt| {
            code_for(
                hosts,
                hosts.version(),
                hex,
                ty,
                Some(fmt),
                None,
                None,
                None,
                &policy(),
            )
            .unwrap()
            .text
        };
        assert!(review(first(), "07feee", "0", "assembly").contains("chain_height"));
        assert!(review(second(), "07feee", "0", "assembly").contains("round_number"));
        let text = review(first(), "0701ee", "0", "assembly");
        assert!(!text.contains("block_height") && text.contains('1'));
        let ir = fitsh_compiler::lang::parse_for("return chain_height()", &policy(), first())
            .unwrap()
            .0;
        let encoded = fitsh_compiler::ir::encode_body(&ir).unwrap();
        let hex = sys::ToHex::to_hex(encoded.as_slice());
        for format in ["fitsh", "fitsh_review", "assembly"] {
            assert!(review(first(), &hex, "1", format).contains("chain_height"));
            assert!(review(second(), &hex, "1", format).contains("round_number"));
        }
    }
}
