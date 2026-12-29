//! The two host implementations are executable only in the explicit live build.
use super::*;
use base::{ActOut, Ledger};
use devchain::{
    configured::{Bindings, DevSpec},
    devcons,
};
use field::{Address, Amount, Fixed16, Hash};
use hvm::hosts::{ExtPolicy, HostSpec};
use sys::{errf, Ret};

protocol::compose_actions! {
    groups: [protocol::action_sets::Guards, vmwire::action_sets::EnvFuncs, vmwire::action_sets::Contracts],
    bind: hvm::bind_actions,
    tx_ext: hvm::HvmTx,
    enum: Action,
    exec_params: protocol::exec::exec_params,
}

fn height(ledger: &mut dyn Ledger, data: &[u8]) -> Ret<ActOut> {
    if !data.is_empty() {
        return Err(errf!("unexpected arguments"));
    }
    Ok(ActOut {
        ret: ledger.env().height.to_be_bytes().to_vec(),
        ..ActOut::none()
    })
}
fn round(_: &mut dyn Ledger, data: &[u8]) -> Ret<ActOut> {
    if !data.is_empty() {
        return Err(errf!("unexpected arguments"));
    }
    Ok(ActOut {
        ret: 29u64.to_be_bytes().to_vec(),
        ..ActOut::none()
    })
}
fn score(_: &mut dyn Ledger, data: &[u8]) -> Ret<ActOut> {
    let [hi, lo, add] = *data else {
        return Err(errf!("expected u16 plus u8"));
    };
    let value = u64::from(u16::from_be_bytes([hi, lo])) + u64::from(add);
    Ok(ActOut {
        ret: value.to_be_bytes().to_vec(),
        ..ActOut::none()
    })
}
const fn rule(b: &HostBinding, policy: ExtPolicy) -> HostSpec {
    HostSpec {
        name: b.row.name,
        kind: b.row.kind(),
        policy,
        ret: b.row.ret,
    }
}
#[derive(Clone)]
pub struct Demo<const OTHER: bool>;
impl<const OTHER: bool> base::ProtocolTypes for Demo<OTHER> {
    type Action = Action;
    type Prelude = protocol::DefaultPreludeTx;
}
impl<const OTHER: bool> DevSpec for Demo<OTHER> {
    const CHAIN_ID: u32 = if OTHER {
        SECOND.chain_id
    } else {
        VERSION.chain_id
    };
    const LIMITS: [u8; 3] = devcons::DEV_GAS_LIMITS;
    fn mint_params() -> base::consensus::MintParams {
        base::consensus::MintParams {
            max_block_txs: 99,
            ..devcons::mint_params()
        }
    }
    fn params() -> Ret<base::params::ParamTable> {
        Ok(devcons::param_table())
    }
    fn prelude(author: Address, reward: Amount) -> Ret<Self::Prelude> {
        Ok(Self::Prelude::new(
            author,
            reward,
            Fixed16::DEFAULT,
            Hash::DEFAULT,
        ))
    }
    fn bindings() -> Ret<Bindings> {
        fn resolve<const OTHER: bool>(kind: u16) -> Option<hvm::ActionCall> {
            match (OTHER, kind) {
                (false, 0x07fe) => Some(height),
                (true, 0x07fe) => Some(round),
                (true, 0x06fe) => Some(score),
                _ => None,
            }
        }
        const FIRST: &[HostSpec] = &[rule(&HEIGHT, ExtPolicy::Any)];
        const NEXT: &[HostSpec] = &[
            rule(&ROUND, ExtPolicy::Any),
            rule(&SCORE, ExtPolicy::ViewOnly),
        ];
        Ok(Bindings {
            expected: if OTHER { SECOND } else { VERSION },
            target: if OTHER { second() } else { first() },
            policies: if OTHER { NEXT } else { FIRST },
            resolve: resolve::<OTHER>,
            diagnostic: resolve::<OTHER>,
        })
    }
}

#[test]
fn simulate_selected_network() {
    use devchain::{
        configured::{mine, open_chain, Network},
        sim::simchain::SimChainFor,
    };
    use fitsh_compiler::lang::bytecode_for;
    use hvm::rt::Value;
    let mut chain = open_chain(
        Network::<Demo<false>>::new(policy()).unwrap(),
        engine::memstore::MemStorage::new(),
    )
    .unwrap();
    assert_eq!(mine(&mut chain, []).unwrap().block().header.height, 1);
    let mut one = SimChainFor::<Demo<false>>::for_network(policy()).unwrap();
    one.advance(17, None).unwrap();
    let caller = devchain::dev_producer(&policy());
    let code = bytecode_for("return chain_height()", &policy(), first(), VERSION).unwrap();
    assert_eq!(
        one.probe(code.clone().into(), caller, 1_000_000).unwrap(),
        Value::U64(17)
    );
    assert!(one
        .probe(vec![7, 1, 238].into(), caller, 1_000_000)
        .is_err());
    let two = SimChainFor::<Demo<true>>::for_network(policy()).unwrap();
    assert_eq!(
        two.probe(code.into(), caller, 1_000_000).unwrap(),
        Value::U64(29)
    );
    let code = bytecode_for("return score(258, 3)", &policy(), second(), SECOND).unwrap();
    assert_eq!(
        two.probe(code.into(), caller, 1_000_000).unwrap(),
        Value::U64(261)
    );
    let b = Demo::<false>::bindings().unwrap();
    assert!(hvm::HostTable::bind_interface(b.target, b.expected, b.policies, |_| None).is_err());
    assert!(hvm::HostTable::bind_interface(b.target, SECOND, b.policies, b.resolve).is_err());
}
