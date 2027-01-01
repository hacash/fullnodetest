use super::*;
use base::corestate::{
    diamond_key, diamond_name_key, diamond_owned_key, diamond_smelt_key, latest_diamond_key,
};
use field::{
    BlockHeight, BytesW1, BytesW4, Decode, DiamondInscript, DiamondName, DiamondNameListMax200,
    DiamondNumber, DiamondNumberAuto, DiamondOwnedForm, DiamondSmelt, DiamondSto, Hash, Inscripts,
    Uint1, Uint2, Uint8, Uint12,
};
use protocol::{
    mainnet::hacd::HacdMint,
    transfer::{TransferHacdFrom, TransferHacdFromTo, TransferHacdSingleTo, TransferHacdTo},
};

pub fn name(n: u32) -> DiamondName {
    let alphabet = b"WTYUIAHXVMEKBSZN";
    DiamondName::from(std::array::from_fn(|i| {
        alphabet[((n >> (4 * i)) & 15) as usize]
    }))
}
pub fn batch(nums: &[u32]) -> DiamondNameListMax200 {
    DiamondNameListMax200::from(nums.iter().copied().map(name).collect()).unwrap()
}
pub fn text(nums: &[u32]) -> String {
    nums.iter().map(|n| name(*n).to_readable()).collect()
}
pub fn one(to: Address, n: u32) -> Act {
    Act::TransferHacdSingleTo(TransferHacdSingleTo::new(name(n), to.into()))
}
pub fn send(from: Address, to: Address, n: u32) -> Act {
    Act::TransferHacdFromTo(TransferHacdFromTo::new(from.into(), to.into(), batch(&[n])))
}
pub fn content(t: u8, b: &[u8]) -> DiamondInscript {
    DiamondInscript {
        engraved_type: Uint1::from(t),
        content: BytesW1::from(b.to_vec()).unwrap(),
    }
}
pub fn primary(a: Address, h: u64, data: Vec<DiamondInscript>) -> DiamondSto {
    DiamondSto {
        status: Uint1::from(1),
        address: a,
        prev_engraved_height: BlockHeight::from(h),
        inscripts: Inscripts::from(data).unwrap(),
    }
}
pub fn read(s: &Snap, n: u32) -> DiamondSto {
    MintStateRead::wrap(&reader(s))
        .diamond(&name(n))
        .unwrap()
        .unwrap()
}
fn smelt(n: u32, a: Address) -> DiamondSmelt {
    DiamondSmelt {
        diamond: name(n),
        number: DiamondNumber::from(n),
        born_height: BlockHeight::from(n as u64 * 5),
        miner_address: a,
        bid_fee: Amount::mei(10),
        average_bid_burn: Uint2::from(10),
        born_hash: Hash::from([42; 32]),
        life_gene: Hash::from([19; 32]),
        ..Default::default()
    }
}
// Only parent rights are seeded here. Mint tests below require supplied proofs.
pub fn seed(
    p: &Snap,
    groups: &[(Address, &[u32])],
    edits: &[(u32, u64, Vec<DiamondInscript>)],
) -> Snap {
    let mut f = p.fork();
    let mut totals = mint(p);
    let mut n = 0;
    let mut entries = 0;
    let mut live = 0;
    for &(a, ids) in groups {
        if ids.is_empty() {
            continue;
        }
        let mut b = balance(p, a);
        b.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(ids.len() as u32));
        f.set(&balance_key(&a), b.encode());
        let list = DiamondOwnedForm {
            names: BytesW4::from(text(ids).into_bytes()).unwrap(),
        };
        f.set(&diamond_owned_key(&a), list.encode());
        for &i in ids {
            let born = smelt(i, a);
            let data = edits.iter().find(|e| e.0 == i).map_or_else(
                || primary(a, 0, vec![]),
                |(_, h, e)| primary(a, *h, e.clone()),
            );
            entries += data.inscripts.length() as u64;
            live += u64::from(data.inscripts.length() != 0);
            f.set(&diamond_key(&name(i)), data.encode());
            f.set(&diamond_name_key(born.number), name(i).encode());
            f.set(&diamond_smelt_key(&name(i)), born.encode());
            if i > n {
                n = i;
                f.set(&latest_diamond_key(), born.encode())
            }
        }
    }
    totals.minted_diamond = DiamondNumber::from(n);
    totals.dia_insc_live_diamond = Uint8::from(live);
    totals.dia_insc_push = Uint8::from(entries);
    totals.diamond_engraved = Uint8::from(entries);
    f.set(MintStateRead::TOTAL_KEY, totals.encode());
    f.freeze().unwrap().0
}
pub fn rights(before: &Snap, out: &Snap, a: Address, ids: &[u32]) {
    let r = reader(out);
    let v = MintStateRead::wrap(&r);
    let stored = v.diamond_owned(&a).unwrap();
    assert_eq!(stored.is_none(), ids.is_empty());
    assert_eq!(stored.unwrap_or_default().readable(), text(ids));
    assert_eq!(balance(out, a).diamond.uint(), ids.len() as u64);
    for &n in ids {
        let d = read(out, n);
        assert_eq!(d.status.uint(), 1);
        assert_eq!(d.address, a);
        assert_eq!(
            v.diamond_name(DiamondNumber::from(n)).unwrap(),
            Some(name(n))
        );
        let birth = diamond_smelt_key(&name(n));
        assert_eq!(out.get(&birth).unwrap(), before.get(&birth).unwrap());
        assert_eq!(v.diamond_smelt(&name(n)).unwrap().unwrap().number.uint(), n);
    }
    assert_eq!(
        before.get(&latest_diamond_key()).unwrap(),
        out.get(&latest_diamond_key()).unwrap()
    );
}
pub fn list_check(a: Address, ids: &[u32]) -> String {
    let a = fit_addr(a);
    let mut src = format!(
        "assert balance_fungible({a},u64_to_fold64(3)) == {}\n",
        ids.len()
    );
    if !ids.is_empty() {
        src += &format!(
            "assert hacd_owner_addrs(0x01 ++ \"{}\") == ({a} as bytes)\n",
            name(ids[0]).to_readable()
        );
    }
    src
}

fn mint_parent(par: &Snap, prev: &DiamondSmelt, d: u128) -> Snap {
    let total = MintTotal {
        minted_diamond: prev.number,
        hacd_bid_burn_238: Uint12::from(d),
        ..Default::default()
    };
    let mut base = counters(par);
    // The modeled historical bid sequence pays 10 HAC per post-30000
    // diamond. Counter deltas in the new candidate must be additional.
    assert_eq!(d % 9, 0);
    base.tx_fee_burn90_238 = Uint12::from(d);
    base.tx_fee_got_total_238 = Uint12::from(d / 9);
    base.tx_fee_pay_total_238 = Uint12::from(d + d / 9);
    let mut accounting = recon(par);
    accounting.protocol_burn = Amount::coin_u128(d, 238);
    let p = set(par, &base::corestate::base_total_key(), base.encode());
    let p = set(&p, HacReconciliation::KEY, accounting.encode());
    let p = set(&p, MintStateRead::TOTAL_KEY, total.encode());
    let p = set(
        &p,
        MintStateRead::HACD_BID_BURN_KEY,
        total.hacd_bid_burn_238.encode(),
    );
    let p = set(&p, &diamond_name_key(prev.number), prev.diamond.encode());
    let p = set(&p, &diamond_smelt_key(&prev.diamond), prev.encode());
    set(&p, &latest_diamond_key(), prev.encode())
}

// The archived proof is read as immutable input. No nonce generation. A proof
// authenticates its historical recipient and predecessor, even when h or the
// bidding account is varied for a rule boundary.
fn archive(n: u32) -> (HacdMint, DiamondSmelt, DiamondSmelt) {
    let line = include_str!("../../../fullnode-tests/tests/fixtures/diamond_windows.tsv")
        .lines()
        .skip(1)
        .chain(include_str!("proofs.tsv").lines().skip(1))
        .find(|r| r.split_once('\t').unwrap().0 == n.to_string())
        .unwrap();
    let cols = line.split('\t').collect::<Vec<_>>();
    let policy = mainnet::params::address_policy();
    let raw = hex::decode(cols[3]).unwrap();
    let (proof, used) = HacdMint::decode(&raw, policy.context()).unwrap();
    assert_eq!(used, if n <= 20000 { 72 } else { 104 });
    assert_eq!(proof.encode(), raw);
    if n <= 20000 {
        assert_eq!(proof.d.custom_message, Hash::default());
    }
    let smelt = |s| {
        let v = hex::decode(s).unwrap();
        let (sm, size) = DiamondSmelt::decode(&v, policy.context()).unwrap();
        assert_eq!(size, v.len());
        assert_eq!(v, sm.encode());
        sm
    };
    let prev = if n == 1 {
        DiamondSmelt::default()
    } else {
        smelt(cols[4])
    };
    let item = smelt(cols[5]);
    assert_eq!(proof.d.number.uint(), n);
    assert_eq!(prev.number.uint() + 1, n);
    if n > 1 {
        assert_eq!(proof.d.prev_hash, prev.born_hash)
    }
    assert_eq!(proof.d.diamond, item.diamond);
    assert_eq!(proof.d.number, item.number);
    assert_eq!(proof.d.address, item.miner_address);
    assert_eq!(proof.d.nonce, item.nonce);
    assert_eq!(item.born_height.uint().to_string(), cols[1]);
    assert_eq!(item.diamond.to_readable(), cols[2]);
    (proof, prev, item)
}
fn mtx(p: &Account, proof: &HacdMint, bid: u64) -> Tx {
    tx(
        2,
        &[p],
        Amount::mei(bid),
        0,
        0,
        vec![Act::HacdMint(proof.clone())],
    )
}
fn prior(chain: &Chain, p: &Account, n: u32, h: u64) -> Snap {
    let (_, mut prev, _) = archive(n);
    let par = init(chain, h, &[(p, if n == 1 { 2 * HAC } else { 100 * HAC })]);
    if n == 1 {
        return par;
    }
    if n == 110001 {
        prev.born_height = BlockHeight::from(899995);
    }
    mint_parent(
        &par,
        &prev,
        u128::from(n.saturating_sub(30001)) * 90_000_000_000,
    )
}
fn check_bid(s: &Snap, n: u32, d: u128) {
    let r = reader(s);
    let v = MintStateRead::wrap(&r);
    assert_eq!(v.get_hacd_bid_burn_238().unwrap().uint(), d);
    assert_eq!(mint(s).hacd_bid_burn_238.uint(), d);
    assert_eq!(mint(s).minted_diamond.uint(), n);
    assert_eq!(
        v.latest_diamond()
            .unwrap()
            .map(|x| x.number.uint())
            .unwrap_or(0),
        n
    );
}
fn owned(s: &Snap, a: Address, names: &str) {
    let r = reader(s);
    let v = MintStateRead::wrap(&r);
    let list = v.diamond_owned(&a).unwrap();
    assert_eq!(list.is_none(), names.is_empty());
    assert_eq!(list.unwrap_or_default().readable(), names);
    assert_eq!(balance(s, a).diamond.uint() as usize * 6, names.len());
    for chunk in names.as_bytes().chunks_exact(6) {
        let z = DiamondName::from(<[u8; 6]>::try_from(chunk).unwrap());
        assert_eq!(v.diamond(&z).unwrap(), Some(primary(a, 0, vec![])));
    }
}
fn post(block: mainnet::BlockRef, par: &Snap, out: &Snap) -> sys::Ret<chain::AdmissionDecision> {
    let hooks = mainnet::MainnetHooks::<Act>::live(mainnet_exec_params::mint_params());
    let now = block.block().header.timestamp.value();
    chain::AdmissionHooks::after_execute(
        &hooks,
        &chain::AdmissionBlock::unbound(block),
        &reader(out),
        &reader(par),
        false,
        now,
    )
}
fn verify_birth(
    par: &Snap,
    out: &Snap,
    receipts: &[TxReceipt],
    p: &Account,
    n: u32,
    bid: u64,
) -> DiamondSmelt {
    let (proof, _, item) = archive(n);
    let h = out.bind().height;
    let hash = out.bind().block_hash;
    let d = mint(par).hacd_bid_burn_238.uint();
    let got = if n > 30000 { bid * HAC / 10 } else { bid * HAC };
    let total = d + u128::from(bid * HAC - got) * 100;
    let average = if n <= 40000 {
        10
    } else {
        (total / (u128::from(n - 30000) * 10_000_000_000) + 1) as u16
    };
    let gene = if n <= 40000 {
        item.life_gene
    } else {
        // Authenticate the intermediate material against an externally stored
        // gene. This binds independent bytes for the historical bid and K.
        let rd = mainnet::diamond::DiamondRound {
            number: proof.d.number,
            prev_hash: proof.d.prev_hash,
        };
        let (_, q) = rd.hashes(proof.d.address, proof.d.nonce, proof.d.custom_message);
        let expected = |k: Hash, fee: &Amount| {
            let mut bytes = [q.as_slice(), k.as_ref()].concat();
            if n > 41000 {
                bytes.extend(fee.encode())
            }
            Hash::from(sys::calculate_hash(bytes))
        };
        assert_eq!(expected(item.born_hash, &item.bid_fee), item.life_gene);
        let gene = expected(hash, &Amount::mei(bid));
        assert_eq!(gene == expected(hash, &zhu(got)), n <= 41000);
        gene
    };
    let sm = DiamondSmelt {
        diamond: proof.d.diamond,
        number: proof.d.number,
        born_height: BlockHeight::from(h),
        born_hash: hash,
        prev_hash: proof.d.prev_hash,
        miner_address: proof.d.address,
        bid_fee: Amount::mei(bid),
        nonce: proof.d.nonce,
        average_bid_burn: Uint2::from(average),
        life_gene: gene,
    };
    let view = reader(out);
    let state = MintStateRead::wrap(&view);
    assert_eq!(state.latest_diamond().unwrap().as_ref(), Some(&sm));
    assert_eq!(
        state.diamond_smelt(&sm.diamond).unwrap().as_ref(),
        Some(&sm)
    );
    assert_eq!(state.diamond_name(sm.number).unwrap(), Some(sm.diamond));
    check_bid(out, n, total);
    assert_eq!(zbal(out, addr(p)), zbal(par, addr(p)) - bid * HAC);
    owned(out, addr(p), "");
    assert!(
        matches!(&business_events(receipts)[..],[MainnetEvent::DiamondMinted(m)] if m.life_gene==gene&&m.average_bid_burn==sm.average_bid_burn)
    );
    assert!(burns(receipts, 4).is_empty());
    note(format!(
        "proof={n} h={h} original_recipient={} name={} bid={bid} D238={total} v={average} Q={}",
        proof.d.address.to_readable(),
        sm.diamond.to_readable(),
        hex::encode(gene.as_ref())
    ));
    sm
}
fn mint_accepted(chain: &Chain, par: &Snap, p: &Account, n: u32, bid: u64) -> Snap {
    let (proof, _, _) = archive(n);
    let txs = [mtx(p, &proof, bid)];
    let block = chain.candidate(par, &txs);
    let (out, r) = verdict_with_receipts(chain, par, &txs, "ACCEPT", "");
    assert!(matches!(
        post(block, par, &out).unwrap(),
        chain::AdmissionDecision::Accept
    ));
    let sm = verify_birth(par, &out, &r, p, n, bid);
    let old = MintStateRead::wrap(&reader(par))
        .diamond_owned(&sm.miner_address)
        .unwrap()
        .unwrap_or_default()
        .readable();
    owned(
        &out,
        sm.miner_address,
        &format!("{old}{}", sm.diamond.to_readable()),
    );
    let got = if n > 30000 { bid * HAC / 10 } else { bid * HAC };
    assert_eq!(check_fees(par, &out, bid * HAC, got, 0), 0);
    assert_eq!(
        zbal(&out, chain.miner),
        zbal(par, chain.miner) + reward(out.bind().height) * HAC + got
    );
    out
}
// Probe the actual published candidate with a signed successor. The captured
// proof cannot follow a different birth block. Only the separate sibling using
// the archived predecessor is expected to succeed.
fn successor(chain: &Chain, p: &Account, out: &Snap, next: u32, fee: u64) -> Snap {
    let (proof, prev, _) = archive(next);
    assert_ne!(proof.d.prev_hash, out.bind().block_hash);
    let par = advance(out, out.bind().height + 5);
    let rejected = decide(
        chain,
        &par,
        &[mtx(p, &proof, fee)],
        "REJECT",
        "prev hash expected",
    );
    assert_eq!(rejected.id(), par.id());
    let bridged = set(&par, &latest_diamond_key(), prev.encode());
    let bridged = set(&bridged, &diamond_smelt_key(&prev.diamond), prev.encode());
    assert_eq!(
        prev.diamond,
        MintStateRead::wrap(&reader(out))
            .latest_diamond()
            .unwrap()
            .unwrap()
            .diamond
    );
    note(
        "Conditional successor branch uses the archived predecessor birth. Ownership and bid accumulators carry over from the preceding strict execution.",
    );
    mint_accepted(chain, &bridged, p, next, fee)
}
fn historical(i: usize, chain: &Chain, p: &Account) {
    let (n, h, bid) = match i {
        1 => (1, 100, 1),
        2 => (20000, 250000, 10),
        3 => (30000, 300000, 10),
        4 => (40000, 400000, 10),
        5 => (40001, 400005, 9),
        6 => (41000, 450000, 10),
        _ => unreachable!(),
    };
    let par = prior(chain, p, n, h);
    let (mut proof, _, _) = archive(n);
    if i == 1 {
        assert_ne!(proof.d.prev_hash, Hash::default());
        proof.d.prev_hash = Hash::default();
        decide(
            chain,
            &par,
            &[mtx(p, &proof, 1)],
            "REJECT",
            "diamond hash result|difficulty does not match",
        );
    }
    let first = mint_accepted(chain, &par, p, n, bid);
    let second = successor(chain, p, &first, n + 1, if i == 1 { 1 } else { 10 });
    let next = archive(n + 1).0;
    match i {
        1 => {
            check_bid(&second, 2, 0);
            incomplete(
                "Observed real first birth with genesis predecessor, zero predecessor fails the fixed proof. Height 105 requires a proof bound to the fresh K.",
            );
        }
        2 => check_bid(&second, 20001, 0),
        3 => {
            check_bid(&second, 30001, 90_000_000_000);
            let third = successor(chain, p, &second, 30002, 10);
            check_bid(&third, 30002, 180_000_000_000);
        }
        4 => check_bid(&second, 40001, 900_090_000_000_000),
        5 => {
            check_bid(&first, 40001, 900_081_000_000_000);
            assert_eq!(
                MintStateRead::wrap(&reader(&second))
                    .latest_diamond()
                    .unwrap()
                    .unwrap()
                    .average_bid_burn
                    .uint(),
                9
            );
            note(
                "Primary birth exact. Descriptive next-average check uses an archived predecessor on an isolated sibling.",
            );
        }
        6 => check_bid(&second, 41001, 990_090_000_000_000),
        _ => unreachable!(),
    }
    if matches!(i, 2..=4 | 6) {
        incomplete(format!(
            "Both proof windows measured with accumulated bid and balances preserved. Second proof requires historical birth instead of the candidate K. Shared recipient = {}.",
            proof.d.address == next.d.address
        ));
    }
}
// Check post-action rejections before publication. Staging succeeds with both
// markers and the new rights visible. Only the parent can be reopened after
// the admission hook refuses the block. A signed sibling is then submitted.
fn auction(i: usize, chain: &Chain, p: &Account, b: &Account, c: &Account) {
    let n = if i < 9 { 107000 } else { 107001 };
    let h = match i {
        7 => 600000,
        8 => 600005,
        _ => 900000,
    };
    let (proof, prev, _) = archive(n);
    let a = proof.d.address;
    let par = init(chain, h, &[(p, 100 * HAC), (b, 100 * HAC), (c, 100 * HAC)]);
    let par = match i {
        7 | 8 => seed(&par, &[(addr(b), &[1])], &[]),
        9 => par,
        10 => seed(
            &fund(&par, a, 100 * HAC),
            &[(a, &[1, 2]), (addr(b), &[3])],
            &[],
        ),
        _ => unreachable!(),
    };
    let old = (n - 30001) as u128 * 90_000_000_000;
    let par = mint_parent(&par, &prev, old);
    if i == 10 {
        return separate_transfer(chain, &par, p, b, c, &proof);
    }
    let send = tx(2, &[b], Amount::mei(1), 0, 1, vec![one(addr(c), 1)]);
    let mut txs = vec![mtx(p, &proof, 7)];
    if i < 9 {
        txs.insert(0, send)
    }
    let verify = |out: &Snap, r: &[TxReceipt], bid: u64| {
        let transfer = if i < 9 { HAC } else { 0 };
        let sm = verify_birth(&par, out, r, p, n, bid);
        assert_eq!(sm.average_bid_burn.uint(), 9);
        owned(out, a, &sm.diamond.to_readable());
        assert_eq!(
            check_fees(
                &par,
                out,
                transfer + bid * HAC,
                transfer + bid * HAC / 10,
                0
            ),
            0
        );
        assert_eq!(zbal(out, chain.miner), 8 * HAC + transfer + bid * HAC / 10);
        if i < 9 {
            assert_eq!(zbal(out, addr(b)), 99 * HAC);
            owned(out, addr(b), "");
            owned(out, addr(c), &text(&[1]));
        }
    };
    if i != 7 {
        let block = chain.candidate(&par, &txs);
        let decoded = chain.engine.decode_block(block.bytes()).unwrap();
        let local = chain
            .engine
            .execute_block(par.clone(), &decoded, &chain.engine.cap_strict())
            .unwrap();
        audit::base_bill(
            chain.miner,
            &par,
            &local.snapshot,
            &txs,
            local.step.receipts().unwrap(),
        );
        verify(
            &local.snapshot,
            &local.step.receipts().unwrap().transactions[1..],
            7,
        );
        let err = post(decoded, &par, &local.snapshot)
            .err()
            .expect("admission should reject");
        assert!(err.is(sys::codes::LEDGER_RULE));
        stop(&err.msg, if i == 8 { "first tx" } else { "less than" });
        for t in &txs {
            assert_eq!(
                CoreStateRead::wrap(&reader(&local.snapshot))
                    .tx_exist(&t.id())
                    .unwrap()
                    .unwrap()
                    .uint(),
                h
            );
            assert_eq!(
                CoreStateRead::wrap(&reader(&par))
                    .tx_exist(&t.id())
                    .unwrap(),
                None
            );
        }
        admission_failure(&par, &block.bytes(), "post-execution LEDGER_RULE", &err.msg);
        check_bid(&par, n - 1, old);
        assert_eq!(zbal(&par, addr(p)), 100 * HAC);
        assert!(par.get(&diamond_key(&proof.d.diamond)).unwrap().is_none());
        if i == 8 {
            owned(&par, addr(b), &text(&[1]));
            owned(&par, addr(c), "");
            txs.reverse()
        } else {
            let retry = mtx(p, &proof, 8);
            assert_eq!(retry.id(), txs[0].id());
            assert_ne!(retry.hash(), txs[0].hash());
            txs[0] = retry
        }
    }
    let (out, r) = verdict_with_receipts(chain, &par, &txs, "ACCEPT", "");
    assert!(matches!(
        post(chain.candidate(&par, &txs), &par, &out).unwrap(),
        chain::AdmissionDecision::Accept
    ));
    verify(&out, &r, if i == 9 { 8 } else { 7 });
    if i < 9 {
        let next = decide(
            chain,
            &out,
            &[tx(2, &[c], Amount::mei(1), 0, 2, vec![one(addr(b), 1)])],
            "ACCEPT",
            "",
        );
        owned(&next, addr(c), "");
        owned(&next, addr(b), &text(&[1]));
        assert_eq!(mint(&next), mint(&out));
    }
}
fn extra_names(par: &Snap, a: Address, ids: &[DiamondName]) -> Snap {
    let mut f = par.fork();
    let mut b = balance(par, a);
    b.diamond = DiamondNumberAuto::from_diamond(&DiamondNumber::from(
        b.diamond.uint() as u32 + ids.len() as u32,
    ));
    f.set(&balance_key(&a), b.encode());
    let mut list = MintStateRead::wrap(&reader(par))
        .diamond_owned(&a)
        .unwrap()
        .unwrap_or_default();
    for (j, &z) in ids.iter().enumerate() {
        let mut sm = smelt(100 + j as u32, a);
        sm.diamond = z;
        list.push_one(&z).unwrap();
        f.set(&diamond_key(&z), primary(a, 0, vec![]).encode());
        f.set(&diamond_smelt_key(&z), sm.encode());
        f.set(&diamond_name_key(sm.number), z.encode());
    }
    f.set(&diamond_owned_key(&a), list.encode());
    f.freeze().unwrap().0
}
fn exact_transfer(to: Address, z: DiamondName) -> Act {
    Act::TransferHacdSingleTo(TransferHacdSingleTo::new(z, to.into()))
}
fn separate_transfer(
    chain: &Chain,
    par: &Snap,
    p: &Account,
    b: &Account,
    c: &Account,
    proof: &HacdMint,
) {
    let z = proof.d.diamond;
    let a = proof.d.address;
    let out = mint_accepted(chain, par, p, 107001, 8);
    check_bid(&out, 107001, 6_930_072_000_000_000);
    let mut layer = base::state::LayeredState::new(std::sync::Arc::new(reader(&out)));
    base::corestate::hacd_transfer_revertible(
        &mut layer,
        &a,
        &addr(b),
        &DiamondNameListMax200::one(z).unwrap(),
        true,
    )
    .unwrap();
    let view = MintStateRead::wrap(&layer);
    let mut sibling = out.fork();
    for who in [a, addr(b)] {
        for key in [balance_key(&who).to_vec(), diamond_owned_key(&who).to_vec()] {
            sibling.set(
                &key,
                base::state::StateRead::get(&layer, &key).unwrap().unwrap(),
            );
        }
    }
    sibling.set(
        &diamond_key(&z),
        view.diamond(&z).unwrap().unwrap().encode(),
    );
    let sibling = sibling.freeze().unwrap().0;
    owned(&sibling, a, &text(&[1, 2]));
    owned(
        &sibling,
        addr(b),
        &format!("{}{}", text(&[3]), z.to_readable()),
    );
    let next = decide(
        chain,
        &sibling,
        &[tx(
            2,
            &[b],
            Amount::mei(1),
            0,
            1,
            vec![exact_transfer(addr(c), z)],
        )],
        "ACCEPT",
        "",
    );
    owned(&next, addr(c), &z.to_readable());
    owned(&next, addr(b), &text(&[3]));
    assert_eq!(
        next.get(&diamond_smelt_key(&z)).unwrap(),
        out.get(&diamond_smelt_key(&z)).unwrap()
    );
    // The archived recipient signed a 12-name payment. Retain its entire
    // original envelope, including fee, timestamp, destination and signature.
    use base::types::BlockBuilder;
    use engine::BlockHasher;
    let raw = hex::decode(include_str!("transfer-632120.hex").trim()).unwrap();
    let policy = mainnet::params::address_policy();
    let transfer = Tx::decode(sys::Bytes::from_slice(&raw), policy.context()).unwrap();
    let to = Address::from(<[u8; 21]>::try_from(&raw[55..76]).unwrap());
    assert_eq!(&raw[34..55], a.as_ref());
    assert_eq!(&raw[32..34], &[0, 6]);
    assert_eq!(raw[76], 12);
    let list = raw[77..149]
        .chunks_exact(6)
        .map(|x| DiamondName::from(<[u8; 6]>::try_from(x).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(list[0], z);
    let aux = extra_names(par, a, &list[1..]);
    let txs = [mtx(p, proof, 8), transfer];
    let mut header = chain.candidate(&aux, &txs).block().header;
    header.timestamp = field::Timestamp::from(1740750000);
    let mut builder = BlockBuilder::new(header);
    for t in &chain.candidate(&aux, &txs).block().txs {
        builder.push_transaction(t.clone()).unwrap();
    }
    builder.update_mrklroot();
    let block = builder
        .finalize(mainnet::X16rs::HASH, policy.context())
        .unwrap();
    let result = chain.run(&aux, &block).unwrap();
    audit::base_bill(
        chain.miner,
        &aux,
        &result.snapshot,
        &txs,
        result.step.receipts().unwrap(),
    );
    let s = &result.snapshot;
    assert!(matches!(
        post(block, &aux, s).unwrap(),
        chain::AdmissionDecision::Accept
    ));
    verify_birth(
        &aux,
        s,
        &result.step.receipts().unwrap().transactions[1..],
        p,
        107001,
        8,
    );
    owned(s, a, &text(&[1, 2]));
    owned(s, to, std::str::from_utf8(&raw[77..149]).unwrap());
    assert_eq!(
        check_fees(&aux, s, 8 * HAC + 48000, 8 * HAC / 10 + 48000, 0),
        0
    );
    assert_eq!(zbal(s, a), 100 * HAC - 48000);
    incomplete(
        "Original reward recipient has a signed kind 6 batch at height 632120. Strict same-block mint and batch pass. The specified kind 5 payment at fee 1 needs a different signature. Exact singleton rights were tested separately through the production state transition and a signed next spend.",
    );
}
fn mint_gate(i: usize, chain: &Chain, p: &Account, a: &Account, b: &Account, c: &Account) {
    let h = if i == 11 { 900001 } else { 900000 };
    let (valid, prev, _) = archive(110001);
    let z = valid.d.diamond;
    let y = name(110002);
    assert_ne!(y, z);
    assert_ne!(prev.life_gene, prev.born_hash);
    let mut par = prior(chain, p, 110001, h);
    par = fund(&par, addr(b), 100 * HAC);
    let mut m = valid.clone();
    match i {
        12 => {
            m.d.number = DiamondNumber::from(110002);
            m.d.prev_hash = prev.life_gene;
        }
        13 => m.d.prev_hash = prev.life_gene,
        14 => m.d.diamond = y,
        15 => par = extra_names(&par, addr(b), &[z]),
        17 => m.d.address = addr(p),
        20 => m.d.address = contract(a, 2).to_addr(),
        21 => {
            let mut addr = [0u8; 21];
            addr[20] = 1;
            m.d.address = Address::from(addr);
        }
        22 => m.d.address = Address::default(),
        _ => {}
    }
    if i == 18 {
        let prior = mtx(p, &m, 10);
        let confirmed = mint_accepted(chain, &par, p, 110001, 10);
        let par = advance(&confirmed, 900005);
        let retry = mtx(p, &m, 11);
        assert_eq!(prior.id(), retry.id());
        assert_ne!(prior.hash(), retry.hash());
        let err = chain
            .block(&par, &[retry])
            .err()
            .expect("duplicate must be rejected");
        stop(&err, "already exist");
        assert_eq!(
            CoreStateRead::wrap(&reader(&par))
                .tx_exist(&prior.id())
                .unwrap()
                .unwrap()
                .uint(),
            900000
        );
        assert_eq!(
            MintStateRead::wrap(&reader(&par))
                .diamond_smelt(&z)
                .unwrap()
                .unwrap()
                .bid_fee,
            Amount::mei(10)
        );
        assert_eq!(zbal(&par, addr(p)), 90 * HAC);
        check_bid(&par, 110001, 7_200_090_000_000_000);
        return;
    }
    let mut actions = vec![Act::HacdMint(m.clone())];
    if i == 17 {
        actions.push(exact_transfer(addr(b), z))
    }
    let ty = if i == 16 { 3 } else { 2 };
    let mut txs = vec![tx(ty, &[p], Amount::mei(10), u8::from(ty == 3), 0, actions)];
    if i == 19 {
        let mut other = valid.clone();
        other.d.diamond = y;
        other.d.address = addr(c);
        txs.push(mtx(b, &other, 11));
        assert_ne!(txs[0].id(), txs[1].id());
    }
    let why = match i {
        11 => "divisible by 5",
        12 => "number expected 110001",
        13 => "prev hash expected",
        14 => "diamond name expected",
        15 => "diamond already exists",
        16 => "tx type 2",
        17 => "must be the only top action",
        19 => "number expected 110002",
        20 => "privakey",
        21 => "system address",
        22 => "diamond hash result|difficulty does not match",
        _ => unreachable!(),
    };
    let out = decide(chain, &par, &txs, "REJECT", why);
    check_bid(&out, 110000, 7_200_000_000_000_000);
    assert_eq!(mint(&out), mint(&par));
    assert_eq!(counters(&out), counters(&par));
    assert_eq!(zbal(&out, addr(p)), 100 * HAC);
    assert_eq!(out.get(&diamond_key(&y)).unwrap(), None);
    assert_eq!(out.get(&diamond_name_key(valid.d.number)).unwrap(), None);
    if i != 15 {
        assert_eq!(out.get(&diamond_key(&z)).unwrap(), None)
    }
    match i {
        11 => {
            mint_accepted(chain, &advance(&par, 900005), p, 110001, 10);
        }
        12 => {
            m.d.prev_hash = prev.born_hash;
            decide(
                chain,
                &par,
                &[mtx(p, &m, 10)],
                "REJECT",
                "number expected 110001",
            );
        }
        15 => {
            owned(&out, addr(b), &z.to_readable());
            let next = decide(
                chain,
                &out,
                &[tx(
                    2,
                    &[b],
                    Amount::mei(1),
                    0,
                    1,
                    vec![exact_transfer(addr(c), z)],
                )],
                "ACCEPT",
                "",
            );
            owned(&next, addr(c), &z.to_readable());
            assert_eq!(
                MintStateRead::wrap(&reader(&next))
                    .diamond_name(DiamondNumber::from(100))
                    .unwrap(),
                Some(z)
            );
            assert_eq!(
                next.get(&diamond_smelt_key(&z)).unwrap(),
                par.get(&diamond_smelt_key(&z)).unwrap()
            );
        }
        16 => {
            use base::types::TxProtocol;
            assert_eq!(txs[0].tx().gas_max_byte(), Some(1));
            let bytes = txs[0].bytes().len() as u64;
            // Type 3 uses the full 10-HAC bid for gas pricing. Byte 1
            // reserves 147 units. Bracket escrow in spendable zhu.
            let reserve = (147 * 10 * HAC).div_ceil(bytes);
            assert!(reserve < 10 * HAC);
            decide(
                chain,
                &fund(&par, addr(p), reserve - 1),
                &txs,
                "REJECT",
                "insufficient|balance",
            );
            decide(
                chain,
                &fund(&par, addr(p), reserve),
                &txs,
                "REJECT",
                "tx type 2",
            );
            note(format!(
                "DIA-016 gas byte 1, {bytes} signed bytes, minimum reserve {reserve} zhu"
            ));
            mint_accepted(chain, &par, p, 110001, 10);
        }
        17 => {
            mint_accepted(chain, &par, p, 110001, 10);
            note(
                "TOP_ONLY precedes proof verification. A matching proof for signer P would be needed for a split positive control. The independent signed batch in DIA-010 tests visibility across transactions.",
            );
        }
        19 => {
            let other = mtx(b, &valid, 11);
            assert_ne!(txs[0].id(), other.id());
            decide(
                chain,
                &par,
                &[txs[0].clone(), other],
                "REJECT",
                "number expected 110002",
            );
            mint_accepted(chain, &par, p, 110001, 10);
            mint_accepted(chain, &par, b, 110001, 11);
            incomplete(
                "Two different declarations and recipients reach the expected second-number failure. The two independently successful bids use one archived proof. The distinct second proof needed for the solo control is unavailable.",
            );
        }
        22 => {
            let zero = Address::default();
            mainnet::diamond::verify_diamond_reward(zero).unwrap();
            let mut layer = base::state::LayeredState::new(std::sync::Arc::new(reader(&par)));
            let mut state = protocol::mainnet::state::MintState::wrap(&mut layer);
            let mut list = DiamondOwnedForm::default();
            list.push_one(&z).unwrap();
            state.diamond_owned_set(&zero, &list);
            state.diamond_set(&z, &primary(zero, 0, vec![]));
            protocol::mainnet::state::balance_hacd_add(&mut state, &zero, &DiamondNumber::from(1))
                .unwrap();
            assert!(state.read().diamond_owned(&zero).unwrap().is_none());
            assert_eq!(
                state.read().diamond(&z).unwrap(),
                Some(primary(zero, 0, vec![]))
            );
            let core = CoreStateRead::wrap(&layer);
            assert_eq!(
                core.balance(&zero).unwrap().unwrap_or_default(),
                Balance::default()
            );
            assert_eq!(
                core.get_base_total()
                    .unwrap()
                    .blackhole_hacd_burn_count
                    .uint(),
                1
            );
            let positive = mint_accepted(chain, &par, p, 110001, 10);
            successor(chain, p, &positive, 110002, 10);
            incomplete(
                "Zero reward eligibility and post-issuance absorption verified separately. Rebinding the archived proof to O fails proof verification. No O-bound 110001 proof to observe its complete birth and kind 4 Burn.",
            );
        }
        _ => {
            mint_accepted(chain, &par, p, 110001, 10);
        }
    }
}

// Inject only a local storage failure for b. Nested transaction checkpoints and
// every other read/write still go through the engine's normal overlay.
#[path = "../fault.rs"]
mod fault;
mod read_fault {
    use super::*;
    use std::sync::atomic::Ordering;
    pub fn run(c: &Chain, p: &Snap, t: Tx) {
        assert_eq!(diamond_key(&name(2)).as_slice(), b"\x0dYWWWWW");
        let (local, hit) = super::fault::interrupted(p);
        let block = c.candidate(&local, std::slice::from_ref(&t));
        decide(
            c,
            &local,
            std::slice::from_ref(&t),
            "ABORT",
            "b read failed",
        );
        assert!(hit.load(Ordering::SeqCst));
        let e = c
            .engine
            .execute_block(local, &block, &c.engine.cap_strict())
            .err()
            .unwrap();
        assert!(e.is_fatal(), "{e:?}");
        decide(c, p, &[t], "REJECT", "not found|not exist");
        note("DIA-032 fatal local read error after unminted name, not a consensus rejection.");
    }
}
fn oversized(c: &Chain, p: &Snap, a: &Account, b: Address, ids: &[u32]) {
    // The typed list caps at 200, so sign the exact 201-item wire image by hand.
    let mut body = vec![2];
    field::Timestamp::from(NOW - 1).encode_to(&mut body);
    addr(a).encode_to(&mut body);
    Amount::mei(1).encode_to(&mut body);
    body.extend_from_slice(&[0, 1, 0, 7]);
    b.encode_to(&mut body);
    body.push(201);
    body.extend_from_slice(text(ids).as_bytes());
    let digest = Hash::from(sys::calculate_hash(&body));
    let sign = field::Sign::create_by(a, &digest);
    body.extend_from_slice(&[0, 1]);
    sign.encode_to(&mut body);
    body.extend_from_slice(&[0, 0]);
    let skeleton = c.candidate(p, &[]);
    let coinbase = &skeleton.block().txs[0];
    let mut header = skeleton.block().header;
    header.mrkl_root = base::types::calculate_mrklroot(&[coinbase.hash(), digest]);
    header.tx_count = 2;
    let mut wire = header.encode();
    wire.extend_from_slice(&coinbase.bytes());
    wire.extend_from_slice(&body);
    let e = c
        .engine
        .decode_block(sys::Bytes::from_slice(&wire))
        .err()
        .expect("201 names decoded");
    stop(&e.msg, "cannot exceed 200");
    admission_failure(p, &wire, "block decoding", &e.msg);
    assert_eq!(balance(p, addr(a)).diamond.uint(), 201);
}

#[test]
fn mint_and_transfer() {
    let [a, b, c, p, r] = [
        "diamond A",
        "diamond B",
        "diamond C",
        "diamond P",
        "diamond R",
    ]
    .map(account);
    let chain = Chain::new(addr(&r));
    let [aa, bb, cc, pp] = [&a, &b, &c, &p].map(addr);
    row_test("DIA", |i, row| {
        match i {
            1..=6 => return historical(i, &chain, &p),
            7..=10 => return auction(i, &chain, &p, &b, &c),
            11..=22 => return mint_gate(i, &chain, &p, &a, &b, &c),
            _ => {}
        }
        let par = init(
            &chain,
            900000,
            &[
                (&a, 100 * HAC),
                (&b, 100 * HAC),
                (&c, 100 * HAC),
                (&p, 100 * HAC),
            ],
        );
        let long = (2..=202).collect::<Vec<_>>();
        let (left, right): (&[u32], &[u32]) = match i {
            23 => (&[1], &[]),
            24 | 25 => (&[1, 2, 3, 4, 5], &[6]),
            26 | 27 => (&[1, 2], &[3]),
            28 | 29 => (&long, &[1]),
            _ => (&[1], &[2]),
        };
        let existing = if matches!(i, 24 | 25) {
            vec![(2, 899700, vec![content(1, b"b")])]
        } else {
            vec![]
        };
        let par = seed(&par, &[(aa, left), (bb, right)], &existing);
        if i == 29 {
            oversized(&chain, &par, &a, bb, &long);
            let split = tx(
                2,
                &[&a],
                Amount::mei(1),
                0,
                87,
                vec![
                    Act::TransferHacdTo(TransferHacdTo::new(bb.into(), batch(&long[..200]))),
                    one(bb, 202),
                ],
            );
            let child = decide(&chain, &par, &[split], "ACCEPT", "");
            rights(&par, &child, aa, &[]);
            rights(&par, &child, bb, &(1..=202).collect::<Vec<_>>());
            return;
        }
        let many = |to: Address, ids: &[u32]| {
            Act::TransferHacdTo(TransferHacdTo::new(to.into(), batch(ids)))
        };
        let acts = match i {
            23 => vec![one(Address::default(), 1)],
            24 => vec![many(bb, &[2, 1])],
            25 => vec![one(bb, 2), one(bb, 1)],
            26 | 27 => vec![
                Act::TransferHacdFromTo(TransferHacdFromTo::new(
                    aa.into(),
                    bb.into(),
                    batch(&[2, 1]),
                )),
                Act::TransferHacdFrom(TransferHacdFrom::new(bb.into(), batch(&[1, 3]))),
            ],
            28 => vec![many(bb, &long[..200]), one(bb, 202)],
            _ => vec![select(
                1,
                1,
                vec![
                    many(
                        cc,
                        match i {
                            30 => &[1, 2],
                            31 => &[1, 2, 3],
                            _ => &[1, 3, 2],
                        },
                    ),
                    one(cc, 1),
                ],
            )],
        };
        let who = match i {
            26 => vec![&p, &a, &b],
            27 => vec![&p, &a],
            _ => vec![&a],
        };
        let t = tx(
            if i >= 30 { 3 } else { 2 },
            &who,
            Amount::mei(1),
            if i >= 30 { 1 } else { 0 },
            0,
            acts,
        );
        if i == 32 {
            return read_fault::run(&chain, &par, t);
        }
        let (out, r) = verdict_with_receipts(
            &chain,
            &par,
            &[t],
            row[8],
            match i {
                23 => "system address|blackhole|unknown",
                27 => "sign",
                31 => "not found|not exist",
                _ => "",
            },
        );
        let all = (1..=202).collect::<Vec<_>>();
        let (new_a, new_b, new_c, new_p): (&[u32], &[u32], &[u32], &[u32]) = match i {
            24 => (&[5, 4, 3], &[6, 2, 1], &[], &[]),
            25 => (&[4, 5, 3], &[6, 2, 1], &[], &[]),
            26 => (&[], &[2], &[], &[1, 3]),
            28 => (&[], &all, &[], &[]),
            30 => (&[], &[2], &[1], &[]),
            _ => (left, right, &[], &[]),
        };
        let paid = if row[8] == "ACCEPT" { HAC } else { 0 };
        let gas = check_fees(&par, &out, paid, paid, 0);
        if i == 30 {
            assert_eq!(r[0].gas_used, 80)
        } else {
            assert_eq!(gas, 0)
        }
        assert_eq!(mint(&par), mint(&out));
        let mut src = String::new();
        for (who2, ids) in [(aa, new_a), (bb, new_b), (cc, new_c), (pp, new_p)] {
            rights(&par, &out, who2, ids);
            for &n in ids {
                let mut d = read(&par, n);
                d.address = who2;
                assert_eq!(read(&out, n), d)
            }
            src += &list_check(who2, ids);
            assert_eq!(
                zbal(&out, who2),
                100 * HAC - if who2 == addr(who[0]) { paid + gas } else { 0 }
            );
        }
        assert_eq!(zbal(&out, chain.miner), if paid > 0 { 9 * HAC } else { 0 });
        probe(&chain, &out, &src);
        let relay = |owners: &[&Account], ops| {
            let t = tx(2, owners, Amount::mei(1), 0, 80, ops);
            decide(&chain, &out, &[t], "ACCEPT", "")
        };
        match i {
            23 => {
                let tip = relay(&[&a], vec![one(bb, 1)]);
                rights(&par, &tip, bb, &[1]);
            }
            24 | 25 => {
                let tip = relay(&[&a], vec![one(cc, 5)]);
                rights(&par, &tip, aa, if i == 24 { &[3, 4] } else { &[4, 3] });
                rights(&par, &tip, cc, &[5]);
            }
            26 => {
                let tip = relay(&[&p], vec![many(cc, &[3, 1])]);
                rights(&par, &tip, cc, &[3, 1]);
            }
            27 => {
                let obs = relay(
                    &[&p, &a, &b],
                    vec![
                        Act::TransferHacdFromTo(TransferHacdFromTo::new(
                            aa.into(),
                            bb.into(),
                            batch(&[2, 1]),
                        )),
                        Act::TransferHacdFrom(TransferHacdFrom::new(bb.into(), batch(&[1, 3]))),
                    ],
                );
                rights(&par, &obs, pp, &[1, 3]);
                rights(&par, &obs, bb, &[2]);
            }
            28 => {
                let child = relay(&[&b], vec![many(cc, &long[..200])]);
                rights(&par, &child, cc, &long[..200]);
                rights(&par, &child, bb, &[1, 202]);
            }
            30 => {
                let obs = decide(
                    &chain,
                    &out,
                    &[
                        tx(2, &[&c], Amount::mei(1), 0, 82, vec![one(aa, 1)]),
                        tx(2, &[&b], Amount::mei(1), 0, 83, vec![one(aa, 2)]),
                    ],
                    "ACCEPT",
                    "",
                );
                rights(&par, &obs, aa, &[1, 2]);
            }
            31 => {
                let corrected = tx(
                    3,
                    &[&a],
                    Amount::mei(1),
                    1,
                    81,
                    vec![select(1, 1, vec![many(cc, &[1, 2]), one(cc, 1)])],
                );
                let (obs, r) = verdict_with_receipts(&chain, &out, &[corrected], "ACCEPT", "");
                assert_eq!(r[0].gas_charged, 80);
                rights(&par, &obs, cc, &[1]);
            }
            _ => {}
        }
    });
}
