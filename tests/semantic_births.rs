//! Historical mint controls. Replay the original bodies including intervening
//! blocks on a funded opening and never replace the predecessor mid-window.
#[path = "semantic/support.rs"]
mod s;
use base::corestate::{balance_key, diamond_key, diamond_owned_key};
use base::{
    corestate::{
        CoreStateRead, HacReconciliation, base_total_key, diamond_name_key, diamond_smelt_key,
        latest_diamond_key,
    },
    types::TxProtocol,
};
use engine::state::ParentBind;
use field::{
    Address, BytesW4, DiamondName, DiamondNumber, DiamondNumberAuto, DiamondOwnedForm, DiamondSto,
};
use field::{Amount, Decode, DiamondSmelt, Encode, Uint12};
use protocol::mainnet::state::{MintStateRead, MintTotal};
use s::*;

fn smelt(number: u32, previous: bool) -> DiamondSmelt {
    let r = include_str!("semantic/assets/proofs.tsv")
        .lines()
        .skip(1)
        .chain(
            include_str!("../fullnode-tests/tests/fixtures/diamond_windows.tsv")
                .lines()
                .skip(1),
        )
        .find(|l| l.split_once('\t').unwrap().0 == number.to_string())
        .unwrap();
    let raw = hex::decode(r.split('\t').nth(if previous { 4 } else { 5 }).unwrap()).unwrap();
    let (d, len) = DiamondSmelt::decode(&raw, mainnet::params::address_policy().context()).unwrap();
    assert_eq!(len, raw.len());
    assert_eq!(d.encode(), raw);
    d
}

struct Leg {
    block: mainnet::BlockRef,
    h: u64,
    n: u32,
    open: u128,
    closed: u128,
}

fn load(c: &Chain, start: u32) -> Vec<Leg> {
    include_str!("semantic/fixtures/births.tsv")
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|v| v[0].parse::<u32>().unwrap() == start)
        .map(|v| {
            let raw = hex::decode(v[5]).unwrap();
            let block = c
                .engine
                .decode_block(sys::Bytes::from_vec(raw.clone()))
                .unwrap();
            assert_eq!(block.bytes().as_ref(), &raw);
            Leg {
                block,
                h: v[1].parse().unwrap(),
                n: v[2].parse().unwrap(),
                open: v[3].parse().unwrap(),
                closed: v[4].parse().unwrap(),
            }
        })
        .collect()
}

fn seed(c: &Chain, legs: &[Leg]) -> Snap {
    let first = &legs[0];
    let mut p = c.parent(first.h);
    for leg in legs {
        for t in leg.block.block().txs.iter().skip(1) {
            p = fund(&p, t.tx().main(), 100_000_000 * 100_000);
            let kinds: Vec<u16> = t
                .tx()
                .actions()
                .iter()
                .map(|a| {
                    let v = a.encode();
                    u16::from_be_bytes([v[0], v[1]])
                })
                .collect();
            note(format!(
                "h{} actions={kinds:?} signer={}",
                leg.h,
                hex::encode(t.tx().main().as_ref())
            ));
        }
    }
    let d = first.open;
    let mut f = p.fork();
    // Two unrelated kind-6 transfers in 630505 spend eleven existing
    // diamonds. Derive the minimal source holding from the signed actions.
    if first.n == 107000 {
        let mut names = vec![];
        let mut holder = None;
        for t in legs.last().unwrap().block.block().txs.iter().skip(2) {
            let data = t.tx().actions()[0].encode();
            assert_eq!(&data[..2], &[0, 6]);
            let a = Address::from(<[u8; 21]>::try_from(&data[2..23]).unwrap());
            assert_eq!(*holder.get_or_insert(a), a);
            assert_eq!(data.len(), 45 + 6 * usize::from(data[44]));
            names.extend_from_slice(&data[45..]);
        }
        assert_eq!(names.len(), 66);
        let a = holder.unwrap();
        let mut b = CoreStateRead::wrap(&reader(&p))
            .balance(&a)
            .unwrap()
            .unwrap_or_default();
        b.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(11));
        f.set(&balance_key(&a), b.encode());
        for chunk in names.chunks_exact(6) {
            let name = DiamondName::from(<[u8; 6]>::try_from(chunk).unwrap());
            let stone = DiamondSto {
                status: 1u8.into(),
                address: a,
                prev_engraved_height: Default::default(),
                inscripts: Default::default(),
            };
            f.set(&diamond_key(&name), stone.encode());
        }
        f.set(
            &diamond_owned_key(&a),
            DiamondOwnedForm {
                names: BytesW4::from(names).unwrap(),
            }
            .encode(),
        );
    }
    let mut counters = CoreStateRead::wrap(&reader(&p)).get_base_total().unwrap();
    counters.tx_fee_burn90_238 = Uint12::from(d);
    counters.tx_fee_got_total_238 = Uint12::from(d / 9);
    counters.tx_fee_pay_total_238 = Uint12::from(d + d / 9);
    let mut recon = HacReconciliation::read(&reader(&p)).unwrap();
    recon.protocol_burn = Amount::coin_u128(d, 238);
    f.set(&base_total_key(), counters.encode());
    f.set(HacReconciliation::KEY, recon.encode());
    if first.n != 1 {
        let prev = smelt(first.n, true);
        assert_eq!(prev.number.uint() + 1, first.n);
        let totals = MintTotal {
            minted_diamond: prev.number,
            hacd_bid_burn_238: Uint12::from(d),
            ..Default::default()
        };
        f.set(MintStateRead::TOTAL_KEY, totals.encode());
        f.set(
            MintStateRead::HACD_BID_BURN_KEY,
            totals.hacd_bid_burn_238.encode(),
        );
        f.set(&diamond_name_key(prev.number), prev.diamond.encode());
        f.set(&diamond_smelt_key(&prev.diamond), prev.encode());
        f.set(&latest_diamond_key(), prev.encode());
    }
    f.stamp_producing_bind(ParentBind {
        height: first.h - 1,
        block_hash: first.block.block().header.prev_hash,
    });
    f.freeze().unwrap().0
}

fn window(start: u32) {
    let c = Chain::new(addr(&account("mint-window verifier")));
    let legs = load(&c, start);
    let mut p = seed(&c, &legs);
    let mut previous = (start != 1).then(|| smelt(start, true));
    let mut minted = vec![];
    for Leg {
        block,
        h,
        n,
        open,
        closed,
    } in legs
    {
        assert_eq!(p.bind().height + 1, h);
        assert_eq!(block.block().header.prev_hash, p.bind().block_hash);
        let view = reader(&p);
        let before = MintStateRead::wrap(&view);
        assert_eq!(before.get_hacd_bid_burn_238().unwrap().uint(), open);
        assert_eq!(before.latest_diamond().unwrap(), previous);
        let out = c.run(&p, &block).unwrap_or_else(|e| panic!("h{h} {e}"));
        assert_eq!(out.height, h);
        p = out.snapshot;
        let view = reader(&p);
        let state = MintStateRead::wrap(&view);
        assert_eq!(state.get_hacd_bid_burn_238().unwrap().uint(), closed);
        let totals = state.get_mint_total().unwrap();
        assert_eq!(totals.hacd_bid_burn_238.uint(), closed);
        if n != 0 {
            let item = smelt(n, false);
            assert_eq!(item.number.uint(), n);
            assert_eq!(item.born_height.uint(), h);
            assert_eq!(item.born_hash, block.hash());
            if let Some(last) = previous {
                assert_eq!(item.prev_hash, last.born_hash);
                assert_eq!(last.number.uint() + 1, n);
            }
            assert_eq!(
                state
                    .diamond_smelt(&item.diamond)
                    .unwrap()
                    .unwrap()
                    .encode(),
                item.encode()
            );
            assert_eq!(state.diamond_name(item.number).unwrap(), Some(item.diamond));
            assert_eq!(
                state.diamond(&item.diamond).unwrap().unwrap().address,
                item.miner_address
            );
            note(format!(
                "BORNS {n} h{h} {open} {closed} {}",
                hex::encode(item.encode())
            ));
            minted.push(item.clone());
            previous = Some(item);
        }
        let expected = previous.as_ref().unwrap();
        assert_eq!(totals.minted_diamond, expected.number);
        assert_eq!(
            state.latest_diamond().unwrap().unwrap().encode(),
            expected.encode()
        );
    }
    assert_eq!(
        minted.len(),
        if matches!(start, 30000 | 40000) { 3 } else { 2 }
    );
    assert_born(&c, &p, &minted);
}

#[test]
fn archived_birth_sequences() {
    for n in [1, 20000, 30000, 40000, 41000, 107000, 110001] {
        verify(&format!("BIRTHS.{n}"), "BLOCK", || window(n));
    }
    finish()
}

/// Use the archived records to prepare the program. The expected bytes
/// never come from the just-produced ledger. Three negative siblings each
/// change one bit of one predicate while preserving the other two.
fn assert_born(c: &Chain, p: &Snap, items: &[DiamondSmelt]) {
    use vmwire::rt::Bytecode::*;
    let signer = account("mint-window verifier");
    let mut names = vec![items.len() as u8];
    let mut owners = Vec::new();
    let mut ids = Vec::new();
    let mut genes = Vec::new();
    for item in items {
        names.extend(item.diamond.encode());
        owners.extend(item.miner_address.encode());
        ids.extend((item.number.uint() as u64).to_be_bytes());
        genes.extend(item.life_gene.encode());
    }
    for wrong in [0u8, 0x14, 0x16, 0x18] {
        let mut code = vec![];
        for (view, field) in [(0x14, &owners), (0x16, &ids), (0x18, &genes)] {
            code.extend([PBUF as u8, names.len() as u8]);
            code.extend_from_slice(&names);
            code.extend([ACTVIEW as u8, view, PBUF as u8, field.len() as u8]);
            code.extend_from_slice(field);
            if wrong == view {
                *code.last_mut().unwrap() ^= 1;
            }
            code.extend([EQ as u8, AST as u8]);
        }
        code.push(END as u8);
        let tx = signed(
            3,
            &[&signer],
            &[],
            zhu(100000),
            99,
            NOW - 1,
            vec![maincall(code)],
        );
        let result = c.block(p, &[tx]);
        if wrong == 0 {
            let s = result.unwrap();
            let view = reader(&s);
            let state = MintStateRead::wrap(&view);
            for item in items {
                assert_eq!(
                    state
                        .diamond_smelt(&item.diamond)
                        .unwrap()
                        .unwrap()
                        .encode(),
                    item.encode()
                );
            }
        } else {
            let err = result.err().unwrap();
            assert!(err.contains("ThrowAbort(652)"), "{err}");
        }
    }
}
