//! Isolated parser and loader probe.
//!
//! Drives ONE parser/loader entry against ONE input file so the fuzz lane
//! can put a hard out-of-process 2s kill budget around
//! every pinned regression sample and every dynamic finding.
//!
//! Exit contract:
//!   0   — entry returned Ok
//!   1   — entry returned a directed error (`Err` with a message)
//!   101 — the entry panicked (caught here, reported as FUZZ-PROBE-PANIC)
//!   (hang) — the probe never exits; the driver kills it at the budget
//!
//! Usage: `fuzz_probe <mode> <path>`
//! Modes:
//!   compile     — full debug+release in-process compile of a .fitsh text
//!   tokenize    — raw-byte tokenizer run (accepts arbitrary bytes)
//!   strip       — tokenize + `strip_for_flavor` (Debug then Release)
//!   asm         — `assemble_ircode` + `format_ircode` on the asm text
//!   decode-code — `<ContractSto as field::Decode>::decode` on raw bytes
//!   decode-hcf1 — `<CalcContainer as field::Decode>::decode` on raw bytes
//!   pack-elf    — `resolve::pack_elf_file` on an (possibly mutated) ELF

use std::process::exit;

use sys::Error;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: fuzz_probe <mode> <path>");
        exit(2);
    }
    let mode = args[1].as_str();
    let path = std::path::PathBuf::from(&args[2]);

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(mode, &path)));
    match outcome {
        Ok(Ok(())) => exit(0),
        Ok(Err(msg)) => {
            // Directed error: must carry a message (a diagnostic that says
            // nothing fails CONVENTIONS §2.8).
            if msg.trim().is_empty() {
                eprintln!("FUZZ-PROBE-EMPTY-ERROR: directed error carries no message");
                exit(101);
            }
            exit(1);
        }
        Err(panic) => {
            let detail = if let Some(s) = panic.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = panic.downcast_ref::<String>() {
                s.clone()
            } else {
                "opaque panic payload".to_string()
            };
            eprintln!("FUZZ-PROBE-PANIC: {detail}");
            exit(101);
        }
    }
}

/// Ok(()) = compiled/decoded; Err(msg) = directed error. Every entry error
/// is normalized to `String` here so mixed error worlds (sys::Error vs
/// io::Error) collapse into the one exit contract.
fn run(mode: &str, path: &std::path::Path) -> Result<(), String> {
    match mode {
        "compile" => {
            let src = std::fs::read_to_string(path).map_err(|e| format!("reading: {e}"))?;
            vm::fitshc::compile_with_rv64im_flavor_at(
                None,
                &src,
                &[],
                &[],
                &[],
                true,
                &[],
                &hacash_params::address_policy(),
            )
            .map_err(err_text)
            .map(|_| ())
        }
        "tokenize" => {
            let bytes = std::fs::read(path).map_err(|e| format!("reading: {e}"))?;
            vm::lang::Tokenizer::new(&bytes, hacash_params::address_policy())
                .parse_with_spans()
                .map_err(err_text)
                .map(|_| ())
        }
        "strip" => {
            let bytes = std::fs::read(path).map_err(|e| format!("reading: {e}"))?;
            let (tokens, spans) = vm::lang::Tokenizer::new(&bytes, hacash_params::address_policy())
                .parse_with_spans()
                .map_err(|e| format!("tokenize: {e}"))?;
            vm::fitshc::debug_flavor::strip_for_flavor(
                tokens,
                spans,
                vm::fitshc::Flavor::Debug,
                None,
            )
            .map_err(err_text)
            .map(|_| ())?;
            // Re-tokenize for the release pass (tokens are consumed).
            let (tokens, spans) = vm::lang::Tokenizer::new(&bytes, hacash_params::address_policy())
                .parse_with_spans()
                .map_err(|e| format!("tokenize: {e}"))?;
            vm::fitshc::debug_flavor::strip_for_flavor(
                tokens,
                spans,
                vm::fitshc::Flavor::Release,
                None,
            )
            .map_err(err_text)
            .map(|_| ())
        }
        "asm" => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("reading: {e}"))?;
            let bytes =
                vm::lang::asm::assemble_ircode(&text).map_err(|e| format!("assemble: {e}"))?;
            vm::lang::asm::format_ircode(&text, vm::lang::asm::AsmFormat::Asm)
                .map_err(err_text)
                .map(|_| ())?;
            // Round the assembled bytes back through the disassembler too:
            // the decode side of the asm entry is equally user-facing.
            vm::lang::asm::disassemble_ircode_asm(&bytes)
                .map_err(err_text)
                .map(|_| ())
        }
        "decode-code" => {
            let bytes = std::fs::read(path).map_err(|e| format!("reading: {e}"))?;
            <vm::contract::ContractSto as field::Decode<chain_policy::DecodeContext<'_>>>::decode(
                &bytes,
                hacash_params::address_policy().context(),
            )
            .map_err(err_text)
            .map(|_| ())
        }
        "decode-hcf1" => {
            let bytes = std::fs::read(path).map_err(|e| format!("reading: {e}"))?;
            vm::calc::container::CalcContainer::decode(&bytes)
                .map_err(|e| format!("{e}"))
                .map(|_| ())
        }
        "pack-elf" => fitshc::resolve::pack_elf_file(
            path,
            &fitshc::resolve::ElfDefaults::default(),
            &vm::calc::SpaceCap::default(),
        )
        .map(|_| ()),
        other => Err(format!("unknown probe mode '{other}'")),
    }
}

fn err_text(e: Error) -> String {
    format!("{e}")
}
