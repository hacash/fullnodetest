//! Strict submission of sealed blocks. In particular B can spend an earlier
//! transfer within the block even when that spend cannot enter an empty pool.
#[path = "support/sealed.rs"]
mod sealed;
use base::CoreStateRead;
use field::{Address, Amount, Encode};
use fullnodetest::{
    minter::{self, mainnet::TxRef},
    wire::{Builder, curtimes, typed},
};
use sealed::submit;
use sys::Account;

fn account(name: &str) -> Account {
    Account::create_by_password(name).unwrap()
}
fn address(a: &Account) -> Address {
    Address::from(*a.address())
}
fn transfer(sender: &Account, to: &Account, amount: u64) -> TxRef {
    let policy = minter::mainnet::params::address_policy();
    let mut tx = Builder::standard_by(2, address(sender), Amount::mei(1), curtimes() - 1).unwrap();
    tx.push_action(typed(protocol::transfer::TransferHacTo::new(
        address(to).into(),
        Amount::mei(amount),
    )))
    .unwrap();
    tx.fill_sign_account(sender, &policy).unwrap();
    tx.finalize(policy.context()).unwrap()
}

#[test]
fn rejected_blocks_leave_no_reward_fee_transaction_or_partial_transfer() {
    let a = account("block-order-a");
    let b = account("block-order-b");
    let c = account("block-order-c");
    let miner = address(&account("block-order-miner"));
    let (node, _pool) = minter::open_unseeded_node(address(&a)).unwrap();
    let ab = transfer(&a, &b, 10);
    let bc = transfer(&b, &c, 9);
    let overspend = transfer(&b, &c, 11);
    let check = |height: u64, amounts: [u64; 4], mined: bool| {
        node.reader()
            .read_canonical(|head, layer| {
                let state = CoreStateRead::wrap(layer);
                assert_eq!(head.tip().height, height);
                for (addr, n) in [address(&a), address(&b), address(&c), miner]
                    .into_iter()
                    .zip(amounts)
                {
                    let expected = if n == 0 {
                        Amount::default()
                    } else {
                        Amount::mei(n)
                    };
                    assert_eq!(state.balance_hac(&addr)?, expected, "account {addr:?}");
                }
                for tx in [&ab, &bc] {
                    assert_eq!(
                        state.tx_exist(&tx.id())?.map(|n| n.uint()),
                        mined.then_some(height)
                    );
                }
                assert!(state.tx_exist(&overspend.id())?.is_none());
                Ok(())
            })
            .unwrap();
    };
    check(0, [100, 0, 0, 0], false);
    assert!(
        submit(&node, miner, 2, &[])
            .unwrap_err()
            .contains("invalid test coinbase")
    );
    check(0, [100, 0, 0, 0], false);
    submit(&node, miner, 1, &[]).unwrap();
    check(1, [100, 0, 0, 1], false);
    let parent = node.reader().head().unwrap();
    for (pair, cause) in [
        ([bc.clone(), ab.clone()], "balance"),
        ([ab.clone(), overspend.clone()], "balance"),
        ([ab.clone(), ab.clone()], "already exists"),
    ] {
        let error = submit(&node, miner, 1, &pair).unwrap_err();
        assert!(error.contains(cause), "{error}");
        assert_eq!(node.reader().head().unwrap(), parent);
        check(1, [100, 0, 0, 1], false);
    }
    submit(&node, miner, 1, &[ab.clone(), bc.clone()]).unwrap();
    // Block 1 paid one HAC. Block 2 pays one more plus the two full type-2 fees.
    check(2, [89, 0, 9, 4], true);
}

#[test]
fn block_discount_quota_rolls_back_at_one_byte_over_and_refills_after_use() {
    use engine::EngineConfig;
    use hvm::budget::{
        BLOCK_BUDGET_START_KEY, BLOCK_BUDGET_USED_KEY, preview_contract_storage_budget,
        read_contract_storage_budget, storage_fee_config,
    };
    use hvm::contract_vm::{ContractStorageFreeBytes, ContractStorageOperation, VmFeePurityParams};
    let policy = minter::mainnet::params::address_policy();
    let signer = account("123457");
    let main = address(&signer);
    let (node, pool) = minter::open_node(main).unwrap();
    let params = minter::mainnet::Mainnet.params().unwrap();
    let cfg = storage_fee_config(&params).unwrap().unwrap();
    let (opening, before, balance) = node
        .reader()
        .read_canonical(|_, layer| {
            let state = CoreStateRead::wrap(layer);
            Ok((
                preview_contract_storage_budget(layer, &cfg, 1)?.unwrap(),
                state.get_base_total()?.contracts,
                state.balance_hac(&main)?,
            ))
        })
        .unwrap();
    assert_eq!(
        (
            opening.remaining_start,
            opening.capacity,
            opening.rate,
            opening.quota
        ),
        (1_000_000, 1_000_000, 1_000, 16_384)
    );
    let free = ContractStorageFreeBytes::read(&params).unwrap();
    let floor = params.get::<VmFeePurityParams>().unwrap().floor_at(1);
    // Use twenty varying byte strings. Each has the same length-prefix width,
    // so changing one character changes the charged size by exactly one byte.
    let catalog = |chars: usize| {
        let mut src = String::from("contract Catalog {\n");
        for i in 0..20 {
            let data = "x".repeat(chars / 20 + usize::from(i < chars % 20));
            src.push_str(&format!(
                "function external item_{i}() -> bytes {{ return \"{i}{data}\" }}\n"
            ));
        }
        src.push('}');
        let (contract, ..) = vm::fitshc::compiler::compile_with_names(&src, &[], &policy).unwrap();
        contract.into_sto()
    };
    let overhead = vmwire::CONTRACT_DEPLOY_CHARGE_OVERHEAD_BYTES;
    let fixed = catalog(3000).encode().len() + overhead - 3000;
    let make = |nonce: u32, billed: usize| {
        let mut deploy = fullnodetest::wire::deploy_action();
        deploy.nonce = field::Uint4::from(nonce);
        deploy.contract = catalog(billed + free.deploy as usize - fixed);
        let target = vmwire::rt::ContractAddress::calculate(&main, &deploy.nonce, &policy).unwrap();
        let bytes = deploy.contract.encode();
        assert_eq!(
            free.billed_bytes(ContractStorageOperation::Deploy, bytes.len() + overhead) as usize,
            billed
        );
        // At full capacity the mainnet discount is ten periods. The expected
        // price is computed here without calling the node's fee calculator.
        let burn = (u128::from(floor) * billed as u128 * 10).div_ceil(1_000_000);
        deploy.protocol_cost = Amount::coin_u128(burn, field::UNIT_238);
        let mut builder =
            Builder::standard_by(3, main, Amount::zhu(10_000), curtimes() - 1).unwrap();
        builder
            .set_gas_max(hacash_params::TX_GAS_BUDGET_CAP_BYTE)
            .unwrap();
        builder.push_action(typed(deploy)).unwrap();
        builder.fill_sign_account(&signer, &policy).unwrap();
        let tx = builder.finalize(policy.context()).unwrap();
        assert!(tx.fee_purity() <= floor);
        (tx, target, bytes, burn)
    };
    let plans: Vec<_> = (1..=4).map(|n| make(n, 4096)).collect();
    let excess = make(4, 4097);
    let mut txs: Vec<_> = plans.iter().map(|p| p.0.clone()).collect();
    txs[3] = excess.0.clone();
    let error = submit(&node, main, 1, &txs).unwrap_err();
    assert!(
        error.contains("discount quota exhausted")
            && error.contains("4097")
            && error.contains("4096"),
        "{error}"
    );
    node.reader()
        .read_canonical(|head, layer| {
            assert_eq!(head.tip().height, 0);
            let state = CoreStateRead::wrap(layer);
            assert_eq!(state.balance_hac(&main)?, balance);
            assert_eq!(state.get_base_total()?.contracts, before);
            for (tx, target, ..) in plans.iter().chain([&excess]) {
                assert!(state.tx_exist(&tx.id())?.is_none());
                assert!(
                    hvm::state::VMStateRead::wrap(layer)
                        .contract(target)?
                        .is_none()
                );
            }
            assert!(read_contract_storage_budget(layer)?.is_none());
            Ok(())
        })
        .unwrap();
    txs[3] = plans[3].0.clone();
    submit(&node, main, 1, &txs).unwrap();
    let bytes: u128 = plans.iter().map(|p| (p.2.len() + overhead) as u128).sum();
    let burn: u128 = plans.iter().map(|p| p.3).sum();
    for height in 1..=17 {
        if height > 1 {
            minter::mine(&node, &pool, main).unwrap();
        }
        let block = node.reader().receipts(height).unwrap().unwrap();
        assert_eq!(block.transactions.len(), if height == 1 { 5 } else { 1 });
        node.reader()
            .read_canonical(|head, layer| {
                assert_eq!(head.tip().height, height);
                let state = CoreStateRead::wrap(layer);
                assert!(state.tx_exist(&excess.0.id())?.is_none());
                for (tx, target, encoded, _) in &plans {
                    assert_eq!(state.tx_exist(&tx.id())?.unwrap().uint(), 1);
                    let stored = hvm::state::VMStateRead::wrap(layer)
                        .contract(target)?
                        .unwrap();
                    assert_eq!(&stored.encode(), encoded);
                }
                let totals = state.get_base_total()?.contracts;
                assert_eq!(totals.deploy_count.uint(), before.deploy_count.uint() + 4);
                assert_eq!(
                    totals.charge_bytes_total.uint(),
                    before.charge_bytes_total.uint() + bytes
                );
                assert_eq!(
                    totals.protocol_cost_burn_238.uint(),
                    before.protocol_cost_burn_238.uint() + burn
                );
                let budget = read_contract_storage_budget(layer)?.unwrap();
                assert_eq!(budget.state_version.uint(), 1);
                assert_eq!(budget.applied_capacity_bytes.uint(), 1_000_000);
                assert_eq!(
                    budget.remaining_bytes.uint(),
                    (1_000_000 - 16_384 + u128::from(height) * 1000).min(1_000_000)
                );
                assert!(layer.get(BLOCK_BUDGET_START_KEY)?.is_none());
                assert!(layer.get(BLOCK_BUDGET_USED_KEY)?.is_none());
                Ok(())
            })
            .unwrap();
    }
}

// Exhaust all orders of the same four signed transactions. The model uses
// whole HAC and includes the one-HAC fee in each debit, independently of
// Amount and of the chain's transfer implementation.
#[test]
fn all_orders_of_four_dependent_transfers_match_a_small_ledger() {
    let users = ["orders-a", "orders-b", "orders-c", "orders-d"].map(account);
    let miner = address(&account("orders-miner"));
    let payments = [(0, 1, 10), (0, 2, 5), (1, 2, 9), (2, 3, 13)];
    let txs = payments.map(|(s, t, n)| transfer(&users[s], &users[t], n));
    let mut counts = [0; 2];
    for i in 0..4 {
        for j in (0..4).filter(|&j| j != i) {
            for k in (0..4).filter(|&k| k != i && k != j) {
                let order = [i, j, k, 6 - i - j - k];
                let (node, _pool) = minter::open_unseeded_node(address(&users[0])).unwrap();
                let mut expected = [100, 0, 0, 0];
                let valid = order.iter().all(|&idx| {
                    let (s, t, n) = payments[idx];
                    if expected[s] < n + 1 {
                        return false;
                    }
                    expected[s] -= n + 1;
                    expected[t] += n;
                    true
                });
                let result = submit(&node, miner, 1, &order.map(|idx| txs[idx].clone()));
                counts[usize::from(valid)] += 1;
                if valid {
                    result.unwrap();
                } else {
                    let reason = result.unwrap_err();
                    assert!(reason.contains("balance"), "{order:?}: {reason}");
                    expected = [100, 0, 0, 0];
                }
                node.reader()
                    .read_canonical(|head, layer| {
                        let state = CoreStateRead::wrap(layer);
                        assert_eq!(head.tip().height, u64::from(valid), "{order:?}");
                        for (addr, n) in users
                            .iter()
                            .map(address)
                            .zip(expected)
                            .chain([(miner, if valid { 5 } else { 0 })])
                        {
                            assert_eq!(
                                state.balance_hac(&addr)?,
                                if n == 0 {
                                    Amount::default()
                                } else {
                                    Amount::mei(n)
                                },
                                "{order:?} {addr:?}"
                            );
                        }
                        for tx in &txs {
                            assert_eq!(
                                state.tx_exist(&tx.id())?.map(|n| n.uint()),
                                valid.then_some(1),
                                "{order:?}"
                            );
                        }
                        Ok(())
                    })
                    .unwrap();
            }
        }
    }
    assert_eq!(counts, [21, 3]);
}

// Removing the last status entry must erase its state row. A default-looking
// response to the next SGET alone cannot distinguish this from an empty map.
#[test]
fn remove_last_committed_status_key_and_recreate_it() {
    let policy = minter::mainnet::params::address_policy();
    let signer = account("123457");
    let main = address(&signer);
    let (node, _pool) = minter::open_node(main).unwrap();
    let src = r#"contract StatusRow {
        function external put() -> u64 {
            assert status_get("k") is nil
            status_put("k", 71 as u64)
            return status_get("k")
        }
        function external clear() -> u64 {
            assert status_get("k") == (71 as u64)
            status_put("k", nil)
            assert status_get("k") is nil
            return 1
        }
    }"#;
    let mut deploy = fullnodetest::wire::deploy_action();
    deploy.nonce = field::Uint4::from(1);
    deploy.contract = vm::fitshc::compiler::compile_with_names(src, &[], &policy)
        .unwrap()
        .0
        .into_sto();
    deploy.protocol_cost = Amount::mei(1);
    let target = vmwire::rt::ContractAddress::calculate(&main, &deploy.nonce, &policy).unwrap();
    let signed = |action, call: bool| {
        let mut tx = Builder::standard_by(3, main, Amount::zhu(10_000), curtimes() - 1).unwrap();
        tx.set_gas_max(128).unwrap();
        if call {
            tx.set_addrlist(field::AddrOrList::from_list(vec![main, target.to_addr()]).unwrap())
                .unwrap();
        }
        tx.push_action(action).unwrap();
        tx.fill_sign_account(&signer, &policy).unwrap();
        tx.finalize(policy.context()).unwrap()
    };
    let call = |body: &str| {
        let code = format!("lib P = 1: {}\n{body}\nreturn 0", target.to_readable());
        let ir = vm::lang::lang_to_ircode(&code, &policy).unwrap();
        let bytecode = vm::ir::convert_ir_to_bytecode(&ir).unwrap();
        signed(
            typed(fullnodetest::wire::main_call(bytecode).unwrap()),
            true,
        )
    };
    let check = |h, present| {
        node.reader()
            .read_canonical(|head, state| {
                assert_eq!(head.tip().height, h);
                let row = hvm::state::VMStateRead::wrap(state)
                    .ctrtstatus(&target)
                    .unwrap();
                assert_eq!(row.is_some(), present);
                Ok(())
            })
            .unwrap()
    };
    submit(&node, main, 1, &[signed(typed(deploy), false)]).unwrap();
    check(1, false);
    submit(&node, main, 1, &[call("assert P.put() == 71")]).unwrap();
    check(2, true);
    let rejected = call("if P.clear() == 1 { throw 7711 }");
    let error = submit(&node, main, 1, &[rejected]).unwrap_err();
    assert!(error.contains("7711"), "{error}");
    check(2, true);
    submit(&node, main, 1, &[call("assert P.clear() == 1")]).unwrap();
    check(3, false);
    submit(
        &node,
        main,
        1,
        &[call("var restored = P.put()\nassert restored == 71")],
    )
    .unwrap();
    check(4, true);
}
