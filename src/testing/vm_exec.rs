//! In-process VM execution helpers (compiled only under `cfg(test)`):
//! encode `value:type` parameter lists into bytecode
//! (`build_push_params`) and run a fitsh script with those params inside a
//! fresh local `TestContext` (`execute_lang_with_params`).
//!
//! Deliberately distinct from the runner's HTTP flow: funding and gas are
//! granted locally (`hac_add` + `gas_initialize`) and the tx is a stub
//! type-3 build. Multi-parameter calls are wrapped in a PACKLIST (2..=254
//! params; zero params push PNIL); unsupported standalone types are
//! rejected. Used by unit tests that exercise VM semantics directly
//! instead of through the node API.

#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
use base::{Context, hac_add};
#[cfg(test)]
use field::{Address, Amount};
#[cfg(test)]
use sys::Account;
#[cfg(test)]
use testkit::sim::context::TestContext;
#[cfg(test)]
use testkit::sim::tx::StubTxBuilder;
#[cfg(test)]
use vm::{Bytecode, CodeType, Value, ValueTy};

#[cfg(test)]
pub fn build_push_params(params: &str) -> sys::Ret<Vec<u8>> {
    use Bytecode::*;
    use ValueTy::*;

    let mut codes = vec![];
    let mut count = 0usize;
    for part in params
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let (value, ty_name) = part.split_once(':').unwrap_or((part, "nil"));
        let ty = ValueTy::from_name(ty_name)?;
        match ty {
            Nil => codes.push(PNIL as u8),
            Bool => codes.push(if value == "true" { PTRUE } else { PFALSE } as u8),
            U8 => {
                codes.extend([
                    PU8 as u8,
                    value
                        .parse::<u8>()
                        .map_err(|e| sys::Error::normal(e.to_string()))?,
                ]);
            }
            U16 => {
                codes.push(PU16 as u8);
                codes.extend(
                    value
                        .parse::<u16>()
                        .map_err(|e| sys::Error::normal(e.to_string()))?
                        .to_be_bytes(),
                );
            }
            U32 => {
                codes.extend([PBUF as u8, 4]);
                codes.extend(
                    value
                        .parse::<u32>()
                        .map_err(|e| sys::Error::normal(e.to_string()))?
                        .to_be_bytes(),
                );
                codes.push(CU32 as u8);
            }
            U64 => {
                codes.extend([PBUF as u8, 8]);
                codes.extend(
                    value
                        .parse::<u64>()
                        .map_err(|e| sys::Error::normal(e.to_string()))?
                        .to_be_bytes(),
                );
                codes.push(CU64 as u8);
            }
            U128 => {
                codes.extend([PBUF as u8, 16]);
                codes.extend(
                    value
                        .parse::<u128>()
                        .map_err(|e| sys::Error::normal(e.to_string()))?
                        .to_be_bytes(),
                );
                codes.push(CU128 as u8);
            }
            Address => {
                let addr = field::Address::from_readable(value)?;
                codes.extend([PBUF as u8, field::Address::SIZE as u8]);
                codes.extend_from_slice(addr.as_bytes());
                codes.extend([CTO as u8, ty as u8]);
            }
            Bytes => {
                let bytes = hex::decode(value).map_err(|e| sys::Error::normal(e.to_string()))?;
                if bytes.len() > u8::MAX as usize {
                    return sys::errf!("bytes parameter too long");
                }
                codes.extend([PBUF as u8, bytes.len() as u8]);
                codes.extend(bytes);
            }
            _ => return sys::errf!("unsupported standalone parameter type {ty_name}"),
        }
        count += 1;
    }

    match count {
        0 => codes.push(PNIL as u8),
        1 => {}
        2..=254 => codes.extend([PU8 as u8, count as u8, PACKLIST as u8]),
        _ => return sys::errf!("parameter number is too much"),
    }
    Ok(codes)
}

#[cfg(test)]
pub fn execute_lang_with_params(lang_script: &str, params: &str) -> sys::Ret<Value> {
    let mut codes = build_push_params(params)?;
    codes.extend(vm::lang::lang_to_bytecode(lang_script)?);

    let main = Address::from(*Account::create_by_password("vm_exec_local_main")?.address());
    let tx = StubTxBuilder::new()
        .ty(3)
        .main(main)
        .addrs(vec![main])
        .fee(Amount::unit238(10_000_000))
        .gas_max(64)
        .tx_size(128)
        .fee_purity(3_200)
        .build();
    let mut ctx = TestContext::new(Arc::new(app::standard_registry()?), Arc::new(tx));
    ctx.env.block.height = 1;
    let services = ctx.services_ref();
    ctx.set_vm(
        services
            .assign_vm(1)
            .ok_or_else(|| sys::Error::fault("standard registry has no VM"))?,
    );
    hac_add(&mut ctx, &main, &Amount::from("20000000000000:238")?)?;
    ctx.gas_initialize(10_000_000)?;
    let (_, result) = vm::main_call(&mut ctx, CodeType::Bytecode, Arc::from(codes))?;
    Ok(result)
}
