//! Evaluate standalone opcode probes on the HVM view sandbox.
#[cfg(test)]
use vm::{Bytecode, Value, ValueTy};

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
                    value.parse::<u8>().map_err(|e| sys::err(e.to_string()))?,
                ]);
            }
            U16 => {
                codes.push(PU16 as u8);
                codes.extend(
                    value
                        .parse::<u16>()
                        .map_err(|e| sys::err(e.to_string()))?
                        .to_be_bytes(),
                );
            }
            U32 => {
                codes.extend([PBUF as u8, 4]);
                codes.extend(
                    value
                        .parse::<u32>()
                        .map_err(|e| sys::err(e.to_string()))?
                        .to_be_bytes(),
                );
                codes.push(CU32 as u8);
            }
            U64 => {
                codes.extend([PBUF as u8, 8]);
                codes.extend(
                    value
                        .parse::<u64>()
                        .map_err(|e| sys::err(e.to_string()))?
                        .to_be_bytes(),
                );
                codes.push(CU64 as u8);
            }
            U128 => {
                codes.extend([PBUF as u8, 16]);
                codes.extend(
                    value
                        .parse::<u128>()
                        .map_err(|e| sys::err(e.to_string()))?
                        .to_be_bytes(),
                );
                codes.push(CU128 as u8);
            }
            Address => {
                let addr = field::Address::from_readable(
                    value,
                    mainnet::params::address_policy().context(),
                )?;
                codes.extend([PBUF as u8, field::Address::SIZE as u8]);
                codes.extend_from_slice(addr.as_bytes());
                codes.extend([CTO as u8, ty as u8]);
            }
            Bytes => {
                let bytes = hex::decode(value).map_err(|e| sys::err(e.to_string()))?;
                if bytes.len() > u8::MAX as usize {
                    return Err(sys::errf!("bytes parameter too long"));
                }
                codes.extend([PBUF as u8, bytes.len() as u8]);
                codes.extend(bytes);
            }
            _ => {
                return Err(sys::errf!(
                    "unsupported standalone parameter type {ty_name}"
                ));
            }
        }
        count += 1;
    }

    match count {
        0 => codes.push(PNIL as u8),
        1 => {}
        2..=254 => codes.extend([PU8 as u8, count as u8, PACKLIST as u8]),
        _ => return Err(sys::errf!("parameter number is too much")),
    }
    Ok(codes)
}

#[cfg(test)]
pub fn execute_lang_with_params(lang_script: &str, params: &str) -> sys::Ret<Value> {
    let mut codes = build_push_params(params)?;
    codes.extend(vm::lang::lang_to_bytecode(
        lang_script,
        &mainnet::params::address_policy(),
    )?);

    use devchain::sim::simchain::{SimChain, SimProfile};
    use hacash_params::{COMPUTE_LIMIT_BYTE, RESOURCE_LIMIT_BYTE, STORAGE_LIMIT_BYTE};
    let profile = SimProfile::new(
        mainnet_exec_params::execution_params(),
        [COMPUTE_LIMIT_BYTE, RESOURCE_LIMIT_BYTE, STORAGE_LIMIT_BYTE],
        mainnet::params::address_policy(),
    );
    SimChain::new(profile)?.run_view(codes.into(), field::Address::default())
}
