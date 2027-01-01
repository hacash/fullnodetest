//! Conditional HOOK-037 policy applied to whole signed blocks. Mainnet
//! and HostPolicyModel start with the same opening and consume the same wire.
use super::*;
use base::{params::ParamTable, state::StateLayer};
use engine::{
    Engine, EngineConfig, ExecutionConfig,
    memstore::MemStorage,
    receipts::{DEFAULT_FEATURES, FEE, Features, GAS_FEE, REWARD, ReceiptConfig},
};
use hvm::hosts::{ExtPolicy, HostSpec, host_specs};
use mainnet::Mainnet;
use serde_json::json;

const HAC: u64 = 100_000_000;

struct HostPolicyModel;
fn policies() -> Vec<HostSpec> {
    let mut specs = host_specs().to_vec();
    assert_eq!(specs.iter().filter(|s| s.kind == 14).count(), 1);
    let transfer = specs.iter_mut().find(|s| s.kind == 14).unwrap();
    assert_eq!(transfer.policy, ExtPolicy::TopOnly);
    transfer.policy = ExtPolicy::EditOnly;
    specs
}
impl base::ProtocolTypes for HostPolicyModel {
    type Action = Action;
    type Prelude = mainnet::CoinbaseTx;
}
impl EngineConfig for HostPolicyModel {
    type Hasher = mainnet::X16rs;
    fn address_policy(&self) -> chain_policy::ChainPolicy {
        Mainnet.address_policy()
    }
    fn params(&self) -> sys::Ret<ParamTable> {
        Mainnet.params()
    }
    fn chain_id(&self) -> u32 {
        Mainnet.chain_id()
    }
    fn mint_params(&self) -> base::consensus::MintParams {
        Mainnet.mint_params()
    }
    fn flags_at(&self, h: u64) -> base::upgrade::UpgradeFlags {
        Mainnet.flags_at(h)
    }
    fn protocol_rules_at(&self, h: u64) -> base::tx_view::ProtocolRules {
        Mainnet.protocol_rules_at(h)
    }
    fn genesis(&self) -> sys::Ret<mainnet::BlockRef> {
        Mainnet.genesis()
    }
    fn genesis_state_rows(&self) -> sys::Ret<Vec<(Vec<u8>, Vec<u8>)>> {
        Mainnet.genesis_state_rows()
    }
}
impl ExecutionConfig for HostPolicyModel {
    type Shared = <Mainnet as ExecutionConfig>::Shared;
    type TxExt = hvm::HvmTx;
    fn bind_execution(
        &self,
        table: &ParamTable,
        policy: &chain_policy::ChainPolicy,
    ) -> sys::Ret<Self::Shared> {
        let proto = table.get_shared::<protocol::params::ProtocolParams>()?;
        let [c, r, s] = mainnet_exec_params::LIMITS.map(|n| proto.decode_gas_budget(n));
        let cap = hvm::rt::SpaceCap::new(0);
        assert_eq!(cap.reentry_level, 1);
        hvm::HvmConfig::bind(
            cap,
            hvm::gas::GasExtra::new(0, c, r, s),
            hvm::rt::GasTable::new(0),
            hvm::HostTable::bind_interface(
                vmwire::catalog::HostInterface::mainnet(),
                vmwire::catalog::MAINNET,
                &policies(),
                Action::host_fn,
            )?,
            hvm::Builtin,
            table,
            policy.clone(),
        )
    }
    fn new_extension(s: &Self::Shared) -> Self::TxExt {
        Mainnet::new_extension(s)
    }
    fn begin_block(s: &Self::Shared, l: &mut dyn StateLayer, h: u64) -> sys::Rerr {
        Mainnet::begin_block(s, l, h)
    }
    fn end_block(s: &Self::Shared, l: &mut dyn StateLayer, h: u64, fast: bool) -> sys::Rerr {
        Mainnet::end_block(s, l, h, fast)
    }
    fn tx_rules(&self) -> &dyn protocol::exec::TxRules {
        Mainnet.tx_rules()
    }
}

struct World {
    chain: Chain,
    sponsor: Account,
    p: Address,
    a: ContractAddress,
    b: ContractAddress,
    u: Address,
}
impl World {
    fn new() -> Self {
        let key = |suffix: &str| account(&format!("receivers/hooks/{suffix}"));
        let sponsor = key("P");
        let p = addr(&sponsor);
        let [a, b] = [1u32, 2].map(|n| {
            ContractAddress::calculate(&p, &n.into(), &mainnet::params::address_policy()).unwrap()
        });
        Self {
            chain: Chain::new(addr(&key("M"))),
            p,
            sponsor,
            a,
            b,
            u: addr(&key("I")),
        }
    }
    fn tx(&self, code: Vec<u8>) -> Tx {
        signed(
            3,
            &[&self.sponsor],
            &[],
            zhu(10_000),
            99,
            NOW - 30,
            vec![main_raw(code)],
        )
    }
    fn setup(&self, receiver: Vec<u8>) -> Snap {
        let issuer = Chain::new(addr(&account("receivers/setup miner")));
        let n = account("receivers/hooks/N");
        let p = fund(
            &fund(&issuer.parent(899_999), self.p, 1_000_000 * HAC),
            addr(&n),
            1_000_000 * HAC,
        );
        let sender = image(
            &[],
            &[],
            vec![hook(55, bc![END]), hook(65, bc![END])],
            vec![],
        );
        let receiver = image(&[], &[], vec![hook(65, receiver)], vec![]);
        let mut txs = vec![];
        for (nonce, contract) in [(1u32, &sender), (2, &receiver)] {
            let deploy = Action::ContractDeploy(vmwire::contract::ContractDeploy {
                protocol_cost: zhu((contract.size() as u64 + 64) * 5_000_000),
                nonce: nonce.into(),
                contract: contract.clone(),
                marks: Default::default(),
                construct_argv: Default::default(),
            });
            txs.push(signed(
                3,
                &[&self.sponsor],
                &[],
                zhu(10_000),
                99,
                NOW - 1000 + nonce as u64,
                vec![deploy],
            ));
        }
        let credit = Action::TransferHacTo(protocol::transfer::TransferHacTo::new(
            field::AddrOrPtr::Addr(self.a.to_addr()),
            zhu(9 * HAC),
        ));
        txs.push(signed(
            3,
            &[&n],
            &[],
            zhu(10_000),
            99,
            NOW - 400,
            vec![credit],
        ));
        let start = fund(&issuer.block(&p, &txs).unwrap(), self.p, 100 * HAC);
        assert_eq!((load(&sender), load(&receiver)), (33, 34));
        check_record(&start, self.a, &sender, &[], 9 * HAC);
        check_record(&start, self.b, &receiver, &[], 0);
        assert!(txs.iter().all(|tx| indexed(&start, tx) == Some(899_999)));
        self.balances(&start, [100 * HAC, 9 * HAC, 0, 0, 0]);
        start
    }
    fn balances(&self, s: &Snap, expected: [u64; 5]) {
        let who = [
            self.p,
            self.a.to_addr(),
            self.b.to_addr(),
            self.u,
            self.chain.miner,
        ];
        assert_eq!(who.map(|a| zbal(s, a)), expected)
    }
}

fn compare(w: &World, engine: &Engine<HostPolicyModel>, p: &Snap, tx: &Tx, role: &str) {
    let at_limit = role == "focal";
    let shallow = role == "depth_one";
    let candidate = w.chain.candidate(p, std::slice::from_ref(tx));
    let raw = candidate.bytes();
    let regular = w.chain.run(p, &candidate);
    let strict = meter::trace(&w.chain, p, std::slice::from_ref(tx), 0);
    if !shallow {
        assert!(regular.as_ref().err().unwrap().contains("ActDisabled(223)"));
        assert_eq!(strict.frames.len(), 2);
        assert_eq!(strict.cost, [226, 39, 0, 0]);
        assert_eq!(strict.error.as_ref().unwrap().code, 604);
    } else {
        assert!(regular.is_ok());
    }
    let body = engine.decode_block(raw.clone()).unwrap();
    assert_eq!(body.hash(), candidate.hash());
    assert_eq!(body.bytes(), raw);
    assert_eq!(engine.params_digest(), w.chain.engine.params_digest());
    let branch = s::publication::Branch::new(p);
    let durable = engine.durable_snapshot().id();
    let result = engine.execute_block(p.clone(), &body, &engine.cap_strict());
    assert_eq!(durable, engine.durable_snapshot().id());
    assert_eq!(indexed(p, tx), None);
    w.balances(p, [100 * HAC, 9 * HAC, 0, 0, 0]);
    let local = meter::model_trace(&w.chain, p, tx, &policies());
    assert_eq!(local.frames.len(), 2);
    assert_eq!(sites(&local, ACTION).len(), if shallow { 1 } else { 2 });
    assert_eq!(local.rebate, 0);
    // Two entry bases cost 48+80. The depth check occurs after both
    // PBUF/ACTION pairs and before either END. No Permit base is paid.
    let mut price = Bill(48 + 80, if shallow { 33 } else { 34 });
    for frame in &local.frames {
        let end = frame.code.len() - 1;
        assert_eq!(frame.code[end], END as u8);
        price.add(&frame.code[..end + usize::from(!at_limit)]);
    }
    assert_eq!(price.price(0, 0), local.cost);
    let actions = sites(&local, ACTION);
    let sender = if role == "no_permit" {
        w.p
    } else {
        w.a.to_addr()
    };
    let payload = [sender.encode(), w.u.encode(), zhu(HAC).encode()].concat();
    assert_eq!(
        actions.last().unwrap().operands.last(),
        Some(&Value::Bytes(payload))
    );
    if !shallow {
        let outer = [w.b.to_addr().encode(), zhu(3 * HAC).encode()].concat();
        assert_eq!(actions[0].operands.last(), Some(&Value::Bytes(outer)));
    }
    assert!(actions.iter().all(|a| a.resumed.is_none() == at_limit));

    note(format!(
        "HOOK-037 {role} regular={:?} model={:?} stop={:?}",
        strict.cost, local.cost, local.error
    ));
    let mut packet = json!({
        "configuration":"HostPolicyModel","chain_id":Mainnet.chain_id(),"kind":14,"policy":"EditOnly","reentry_level":1,
        "params_digest":hex::encode(engine.params_digest()),"role":role,
        "local":local.cost,"frames":local.frames.len(),"action_sites":sites(&local,ACTION).len(),
        "txid":hex::encode(tx.id().as_ref()),"height":900000,"parent":hex::encode(p.id().as_bytes()),
        "hash":hex::encode(body.hash().as_ref()),"wire":hex::encode(raw.as_ref()),
    });
    if at_limit {
        assert_eq!(local.cost, [226, 43, 0, 0]);
        let err = result.err().expect("depth guard must refuse");
        assert_eq!((err.origin, err.code), (5, 604));
        assert!(err.msg.contains("OutOfCallDepth(407)"));
        assert!(err.msg.contains("depth 2 exceeded limit 1"));
        assert_eq!(local.error.as_ref().unwrap().msg, err.msg);
        assert!(local.frames.iter().all(|f| f.returned.is_none()));
        packet["outcome"] = json!("REJECT");
        packet["error"] = json!(format!("{err:?}"));
        packet["publication"] = branch.inspect(p, None);
    } else {
        let out = result.unwrap();
        assert!(local.error.is_none());
        assert!(local.frames.iter().all(|f| f.returned == Some(Value::Nil)));
        assert_eq!(
            local.cost,
            if shallow {
                [179, 39, 0, 0]
            } else {
                [228, 43, 0, 0]
            }
        );
        let used = local.used() as u64;
        let bill = used * 500 + 10_000;
        let due = if shallow {
            [100 * HAC - bill, 8 * HAC, 0, HAC, 8 * HAC + 10_000]
        } else {
            [96 * HAC - bill, 9 * HAC, 3 * HAC, HAC, 8 * HAC + 10_000]
        };
        w.balances(&out.snapshot, due);
        assert_eq!(indexed(&out.snapshot, tx), Some(900_000));
        assert_eq!(out.step.parent(), p.id());
        assert_eq!(out.step.child(), out.snapshot.id());
        assert_eq!(out.snapshot.bind().block_hash, body.hash());
        assert_eq!(out.height, 900_000);
        let receipt = out.step.receipts().unwrap();
        assert_eq!(receipt.block_hash, body.hash());
        if shallow {
            let main = regular.unwrap();
            assert_eq!(strict.cost, local.cost);
            assert_eq!(main.snapshot.id(), out.snapshot.id());
            assert_eq!(main.step.receipts().unwrap().encode(), receipt.encode());
        }
        let changes: Vec<_> = out
            .step
            .delta()
            .changes()
            .iter()
            .map(|(k, v)| {
                let original = p.get(k).unwrap();
                assert_eq!(&out.snapshot.get(k).unwrap(), v);
                json!([
                    hex::encode(k),
                    original.as_deref().map(hex::encode),
                    v.as_deref().map(hex::encode)
                ])
            })
            .collect();
        packet["outcome"] = json!("ACCEPT");
        packet["child"] = json!(hex::encode(out.child_id.as_bytes()));
        packet["changes"] = json!(changes);
        packet["publication"] = branch.inspect(p, Some((&out, raw)));
        packet["receipts"] = json!(hex::encode(receipt.encode()));
        packet["gas"] = json!(
            receipt
                .transactions
                .iter()
                .map(|t| [t.gas_used, t.gas_charged])
                .collect::<Vec<_>>()
        );
        assert_eq!(packet["gas"], json!([[0, 0], [used, used]]));
    }
    note(format!("HOST_MODEL {packet}"));
}

#[test]
fn policy_and_reentry() {
    verify("EDITION.HOOK-037", "MODEL_BLOCK", || {
        let w = World::new();
        let features = Features::from_groups(DEFAULT_FEATURES.iter().copied().chain([
            FEE,
            GAS_FEE,
            REWARD,
            protocol::receipt::BURN,
            protocol::mainnet::receipt::CHANNEL,
            protocol::mainnet::receipt::ASSET_CREATE,
            protocol::mainnet::receipt::INSCRIPTION,
            protocol::mainnet::receipt::DIAMOND_MINT,
        ]));
        let storage = MemStorage::with_receipts(Some(ReceiptConfig {
            features,
            open_height: 0,
            keep_blocks: 4096,
        }));
        let engine = Engine::open(HostPolicyModel, storage).unwrap();
        let send = |from: Address| {
            let mut code = vec![];
            put_literal(
                &mut code,
                &[from.encode(), w.u.encode(), zhu(HAC).encode()].concat(),
            );
            code.extend(bc![ACTION, 14, END]);
            code
        };
        let mut main = vec![];
        put_literal(
            &mut main,
            &[w.b.to_addr().encode(), zhu(3 * HAC).encode()].concat(),
        );
        main.extend(bc![ACTION, 1, END]);
        let outer = w.tx(main);
        let inner = send(w.a.to_addr());
        let p = w.setup(inner.clone());
        compare(&w, &engine, &p, &outer, "focal");
        compare(&w, &engine, &p, &w.tx(inner), "depth_one");
        let q = w.setup(send(w.p));
        compare(&w, &engine, &q, &outer, "no_permit");
    });
    finish();
}
