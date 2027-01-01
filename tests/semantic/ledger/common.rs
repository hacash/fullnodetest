//! Ledger fixtures for independent signed block tests.
#![allow(dead_code)]
use crate::s::*;
use base::{
    CoreStateRead,
    corestate::{HacReconciliation, balance_key},
};
use field::{AddrOrPtr, Address, Amount, Balance, BytesW2, ChainIDList, Encode, Uint4};
use protocol::{
    guard::{BalanceFloor, ChainAllow, HeightScope, RequiredSigners},
    receipt::EventData,
    transfer::{TransferHacFrom, TransferHacFromTo, TransferHacTo},
};
use sys::Account;
use vmwire::rt::{CodeStuff, ContractAbstCall, ContractAbstCallList, ContractAddress, ContractSto};
pub const H: u64 = 900_000;
pub const ONE: u64 = 100_000_000;
pub const START: u64 = 100 * ONE;
pub fn pay(to: Address, v: Amount) -> Act {
    Act::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(to), v))
}
pub fn from(a: Address, v: Amount) -> Act {
    Act::TransferHacFrom(TransferHacFrom::new(AddrOrPtr::Addr(a), v))
}
pub fn move_hac(a: Address, b: Address, v: Amount) -> Act {
    Act::TransferHacFromTo(TransferHacFromTo::new(
        AddrOrPtr::Addr(a),
        AddrOrPtr::Addr(b),
        v,
    ))
}
pub fn interval(l: u64, r: u64) -> Act {
    Act::HeightScope(HeightScope::new(l.into(), r.into()))
}
pub fn allow(ids: &[u32]) -> Act {
    Act::ChainAllow(ChainAllow::new(
        ChainIDList::from(ids.iter().copied().map(Uint4::from).collect()).unwrap(),
    ))
}
pub fn floor(a: Address, hac: Amount, sat: u64) -> Act {
    Act::BalanceFloor(BalanceFloor::new(
        AddrOrPtr::Addr(a),
        hac,
        sat.into(),
        Default::default(),
    ))
}
pub fn require(who: &[Address]) -> Act {
    Act::RequiredSigners(RequiredSigners::create_by_addrs(who.to_vec()).unwrap())
}
pub fn s11(a: Act) -> Act {
    select(1, 1, vec![a])
}
pub fn group(a: Act) -> mainnet::AstSelect {
    match a {
        Act::AstSelect(s) => s,
        x => mainnet::AstSelect {
            exe_min: 1,
            exe_max: 1,
            actions: vec![x],
        },
    }
}
pub fn branch(c: Act, y: Act, n: Act) -> Act {
    Act::AstIf(mainnet::AstIf::new(group(c), group(y), group(n)))
}
pub fn wrap(a: Act, times: usize) -> Act {
    (0..times).fold(a, |v, _| s11(v))
}
pub fn index(p: &Snap, tx: &Tx) -> Option<u64> {
    CoreStateRead::wrap(&reader(p))
        .tx_exist(&tx.id())
        .unwrap()
        .map(|v| v.uint())
}
pub fn bal(p: &Snap, a: Address) -> Balance {
    CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
}
pub fn put(p: &Snap, a: Address, b: Balance) -> Snap {
    set(p, &balance_key(&a), b.encode())
}
pub fn hac(p: &Snap, a: Address) -> Amount {
    bal(p, a).hacash
}
pub fn recon(p: &Snap) -> HacReconciliation {
    HacReconciliation::read(&reader(p)).unwrap()
}
pub fn failure<T>(result: Result<T, String>, why: &str) -> String {
    let error = result.err().expect("expected rejection");
    assert!(
        why.split('|')
            .any(|s| !s.is_empty() && error.to_lowercase().contains(&s.to_lowercase())),
        "expected {why:?}, got {error}"
    );
    error
}
pub fn events(o: &engine::receipts::ExecuteProduct, tx: usize) -> Vec<(Vec<u32>, EventData)> {
    o.step.receipts().unwrap().transactions[tx]
        .events
        .iter()
        .map(|e| {
            (
                e.path.as_slice().to_vec(),
                EventData::decode(e, mainnet::params::address_policy().context()).unwrap(),
            )
        })
        .collect()
}
pub fn hook(id: u8, bytes: Vec<u8>) -> ContractAbstCall {
    ContractAbstCall {
        sign: [id].into(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(bytes).unwrap(),
        },
        ..Default::default()
    }
}
pub fn image(hooks: Vec<ContractAbstCall>) -> ContractSto {
    ContractSto {
        abstcalls: ContractAbstCallList::from(hooks).unwrap(),
        ..Default::default()
    }
}
pub fn deploy(n: u32, image: &ContractSto) -> Act {
    Act::ContractDeploy(vmwire::contract::ContractDeploy {
        protocol_cost: zhu((image.size() as u64 + 64) * 5_000_000),
        nonce: n.into(),
        marks: Default::default(),
        construct_argv: Default::default(),
        contract: image.clone(),
    })
}
pub fn contract_id(owner: Address, n: u32) -> ContractAddress {
    ContractAddress::calculate(&owner, &n.into(), &mainnet::params::address_policy()).unwrap()
}
pub struct Book {
    pub chain: Chain,
    pub a: Account,
    pub b: Account,
    pub c: Account,
    pub miner: Account,
    pub witness: Account,
    pub aa: Address,
    pub bb: Address,
    pub cc: Address,
    pub mm: Address,
    pub ww: Address,
}
impl Book {
    pub fn new() -> Self {
        let [a, b, c, miner, witness] = [
            "semantic A",
            "semantic B",
            "semantic C",
            "semantic miner",
            "semantic witness",
        ]
        .map(account);
        let [aa, bb, cc, mm, ww] = [&a, &b, &c, &miner, &witness].map(addr);
        Self {
            chain: Chain::new(mm),
            a,
            b,
            c,
            miner,
            witness,
            aa,
            bb,
            cc,
            mm,
            ww,
        }
    }
    pub fn parent(&self, h: u64) -> Snap {
        fund(
            &fund(&self.chain.parent(h), self.aa, START),
            self.ww,
            1000 * ONE,
        )
    }
    pub fn install(&self, p: &Snap, n: u32, body: &ContractSto) -> (Snap, Address) {
        let tx = signed(
            3,
            &[&self.witness],
            &[],
            zhu(10_000),
            99,
            NOW - 900 - n as u64,
            vec![deploy(n, body)],
        );
        let child = self
            .chain
            .block(p, &[tx])
            .expect("signed contract installation");
        (child, contract_id(self.ww, n).to_addr())
    }
    // A fresh signer tests lower AND upper bounds without modifying tested
    // principals. A failed assertion aborts this separate witness block.
    pub fn exact(&self, p: &Snap, balances: &[(Address, u64)]) {
        let mut checks = vec![];
        for &(who, n) in balances {
            assert_ne!(who, self.ww);
            assert_ne!(who, self.mm);
            if n > 0 {
                checks.push(floor(who, zhu(n), 0))
            }
            checks.push(branch(
                floor(who, zhu(n + 1), 0),
                interval(p.bind().height + 2, 0),
                select(0, 0, vec![]),
            ));
        }
        // This is a business leaf. The self-payment has no net effect.
        checks.push(pay(self.ww, zhu(1)));
        let tx = signed(3, &[&self.witness], &[], zhu(1), 64, NOW - 997, checks);
        let child = self.chain.block(p, &[tx]).expect("signed equality witness");
        for &(who, n) in balances {
            assert_eq!(zbal(&child, who), n);
        }
    }
}
pub fn tex(signer: &Account, repeats: u32, cells: Vec<protocol::tex::TexCell>) -> Act {
    use protocol::tex::{TexCellExecute, TexCellRepeat};
    let t = TexCellExecute::create_signed(addr(signer), cells, signer).unwrap();
    if repeats == 1 {
        Act::TexCellExecute(t)
    } else {
        Act::TexCellRepeat(TexCellRepeat::from_signed(&t, repeats.try_into().unwrap()).unwrap())
    }
}
pub fn cond(who: &Account, t: u32) -> Act {
    tex(
        who,
        t,
        vec![protocol::tex::TexCell::CondChainIdEq {
            chainid: 0u32.into(),
        }],
    )
}
pub fn tx_mark(p: &Snap, tx: &Tx, h: u64) -> Snap {
    let mut k = vec![0x0a];
    k.extend(tx.id().as_ref());
    let p = set(p, &k, field::BlockHeight::from(h).encode());
    assert_eq!(index(&p, tx), Some(h));
    p
}
pub fn totals(p: &Snap) -> base::corestate::BaseTotal {
    CoreStateRead::wrap(&reader(p)).get_base_total().unwrap()
}
pub fn title(p: &Snap, a: Address, names: &[[u8; 6]]) -> Snap {
    use base::corestate::*;
    use field::{
        BytesW4, DiamondName, DiamondNumber, DiamondNumberAuto, DiamondOwnedForm, DiamondSmelt,
        DiamondSto, Hash,
    };
    use protocol::mainnet::state::{MintStateRead, MintTotal};
    let mut b = bal(p, a);
    b.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(names.len() as u32));
    let mut f = p.fork();
    f.set(&balance_key(&a), b.encode());
    f.set(
        &diamond_owned_key(&a),
        DiamondOwnedForm {
            names: BytesW4::from(names.concat()).unwrap(),
        }
        .encode(),
    );
    for (i, name) in names.iter().enumerate() {
        let name = DiamondName::from(*name);
        let number = DiamondNumber::from(i as u32 + 1);
        let s = DiamondSto {
            status: 1u8.into(),
            address: a,
            ..Default::default()
        };
        let r = DiamondSmelt {
            diamond: name,
            number,
            born_height: ((i as u64 + 1) * 5).into(),
            miner_address: a,
            bid_fee: Amount::mei(10),
            average_bid_burn: 10u16.into(),
            born_hash: Hash::from([42; 32]),
            life_gene: Hash::from([19; 32]),
            ..Default::default()
        };
        f.set(&diamond_key(&name), s.encode());
        f.set(&diamond_name_key(number), name.encode());
        f.set(&diamond_smelt_key(&name), r.encode());
        f.set(&latest_diamond_key(), r.encode());
    }
    f.set(
        MintStateRead::TOTAL_KEY,
        MintTotal {
            minted_diamond: DiamondNumber::from(names.len() as u32),
            ..Default::default()
        }
        .encode(),
    );
    f.freeze().unwrap().0
}
pub fn channel_open(id: field::ChannelId, a: Address, x: u64, b: Address, y: u64) -> Act {
    Act::ChannelOpen(protocol::mainnet::channel::ChannelOpen {
        channel_id: id,
        left_bill: field::AddrHac {
            address: a,
            amount: Amount::mei(x),
        },
        right_bill: field::AddrHac {
            address: b,
            amount: Amount::mei(y),
        },
    })
}
pub fn channel_close(id: field::ChannelId) -> Act {
    Act::ChannelClose(protocol::mainnet::channel::ChannelClose { channel_id: id })
}
pub fn fold(n: u64) -> field::Fold64 {
    field::Fold64::from(n).unwrap()
}
pub fn asset(s: u64, n: u64) -> field::AssetAmt {
    field::AssetAmt {
        serial: fold(s),
        amount: fold(n),
    }
}
pub fn holding(s: &Snap, a: Address, i: u64) -> u64 {
    bal(s, a).asset(fold(i)).map_or(0, |v| v.amount.uint())
}
pub fn add_asset(p: &Snap, i: u64, issuer: Address, total: u64, groups: &[(Address, u64)]) -> Snap {
    use protocol::mainnet::state::MintStateRead;
    let mut t = MintStateRead::wrap(&reader(p)).get_mint_total().unwrap();
    let meta = field::AssetSmelt {
        serial: fold(i),
        supply: fold(total),
        issuer,
        decimal: 2u8.into(),
        ticket: field::BytesW1::from(b"TK".to_vec()).unwrap(),
        name: field::BytesW1::from(b"Token".to_vec()).unwrap(),
    };
    let mut s = set(p, &base::corestate::asset_key(&fold(i)), meta.encode());
    t.created_asset = field::Uint8::from(t.created_asset.uint() + 1);
    t.asset_issue_burn_238 = field::Uint12::from(t.asset_issue_burn_238.uint() + 80_000_000_000);
    s = set(&s, MintStateRead::TOTAL_KEY, t.encode());
    for &(a, n) in groups {
        let mut b = bal(&s, a);
        b.asset_set(asset(i, n)).unwrap();
        s = put(&s, a, b)
    }
    s
}
pub fn proof(lock: Vec<u8>) -> (Address, Act) {
    let w = vmwire::contract::P2SHScriptProve {
        argvkey: BytesW2::from(vec![0xaa]).unwrap(),
        adrlibs: Default::default(),
        codeconf: Default::default(),
        lockbox: BytesW2::from(lock).unwrap(),
        merkels: Default::default(),
        marks: Default::default(),
    };
    let s = vmwire::rt::calc_scriptmh_from_lockbox(
        &w.adrlibs,
        vmwire::rt::CodeConf::parse(0).unwrap(),
        &w.lockbox,
        &w.merkels,
        &mainnet::params::address_policy(),
    )
    .unwrap()
    .address;
    assert_eq!(s.version(), 5);
    (s, Act::P2SHScriptProve(w))
}
