use crate::testing::*;

const VAULT: &str = "V4StrategyVault";
const ATTACKER: &str = "V4VaultReenterAttacker";
const MAIN_PASSWORD: &str = "123457";
const TX_FEE: &str = "1:248";
const V4_VAULT_GAS_MAX: u8 = 255;

fn v4_strategy_vault_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4StrategyVault {
    const PRECISION = 10000
    const PERFORMANCE_FEE = 1000
    const VIRTUAL_ASSETS = 1000000000
    const VIRTUAL_SHARES = 1000000000

    abstract PayableHAC(from_addr: address, hacash: bytes) {
        var zhu = hac_to_zhu(hacash) as u128
        assert zhu > 0

        var donation = memory_get("donation")
        if donation is not nil {
            self.add_cash_assets(zhu)
            memory_put("donation", nil)
            return 0
        }

        var role = memory_get("deposit_role")
        assert role is not nil
        self.deposit_role(role as bytes, zhu)
        memory_put("deposit_role", nil)
        return 0
    }

    abstract PermitHAC(to_addr: address, hacash: bytes) {
        var out = memory_get("out_hac")
        assert out is not nil
        assert hacash == (out as bytes)
        memory_put("out_hac", nil)
        return 0
    }

    function external prepare_deposit(role: bytes) -> u32 {
        memory_put("deposit_role", role)
        return 0
    }

    function external prepare_donation() -> u32 {
        memory_put("donation", 1)
        return 0
    }

    function external strategy_invest(zhu: u64) -> u32 {
        var amount = zhu as u128
        var cash = self.load_cash()
        assert cash >= amount
        self.save_cash(cash - amount)
        var invested = self.load_invested()
        self.save_invested(invested + amount)
        return 0
    }

    function external report_profit(zhu: u64) -> u32 {
        self.apply_profit(zhu as u128)
        return 0
    }

    function external report_profit_then_fail(zhu: u64) -> u32 {
        self.apply_profit(zhu as u128)
        throw 901
    }

    function external report_loss(zhu: u64) -> u32 {
        var loss = zhu as u128
        var invested = self.load_invested()
        if loss > invested {
            loss = invested
        }
        var total_assets = self.load_total_assets()
        if loss > total_assets {
            loss = total_assets
        }
        self.save_invested(invested - loss)
        self.save_total_assets(total_assets - loss)
        return 0
    }

    function external withdraw_role(role: bytes, shares: u128) -> u64 {
        var locked = storage_load("withdrawing")
        assert locked is nil
        self.save_u128("withdrawing", 1 as u128)

        var assets = self.withdraw_accounting(role, shares)
        memory_put("out_hac", zhu_to_hac(assets as u64))
        return assets as u64
    }

    function external finish_withdraw() -> u32 {
        var locked = storage_load("withdrawing")
        assert locked is not nil
        storage_del("withdrawing")
        return 0
    }

    function external run_rounding_dust(n: u64) -> u32 {
        var i = 0 as u64
        while i < n {
            self.rounding_dust_cycle()
            i = i + 1
        }
        return 0
    }

    function external run_rounding_dust_once() -> u32 {
        return self.rounding_dust_cycle()
    }

    function external ircode shares_of(role: bytes) -> u128 {
        return self.load_role_shares(role)
    }

    function external ircode get_total_assets() -> u128 {
        return self.load_total_assets()
    }

    function external ircode get_total_shares() -> u128 {
        return self.load_total_shares()
    }

    function external ircode get_cash() -> u128 {
        return self.load_cash()
    }

    function external ircode get_invested() -> u128 {
        return self.load_invested()
    }

    function external ircode get_share_price() -> u128 {
        return self.calc_share_price()
    }

    function external ircode check_cycle() -> u64 {
        if self.load_total_assets() != (421136365 as u128) { return 10 }
        if self.load_total_shares() != (500000000 as u128) { return 11 }
        if self.load_role_shares("A") != (500000000 as u128) { return 12 }
        if self.load_role_shares("B") != (0 as u128) { return 13 }
        if self.load_role_shares("fee") != (0 as u128) { return 14 }
        if self.load_cash() != (0 as u128) { return 15 }
        if self.load_invested() != (421136365 as u128) { return 16 }
        if self.calc_share_price() != (8422 as u128) { return 17 }
        return 1
    }

    function external ircode check_first_donation_attack() -> u64 {
        var b = self.load_role_shares("B")
        if b < (400000000 as u128) { return 20 }
        if self.load_role_shares("A") != (0 as u128) { return 21 }
        if self.load_u128("last_withdraw") > (5 as u128) { return 22 }
        if self.load_total_shares() != b { return 23 }
        if self.load_total_assets() < (1999999990 as u128) { return 24 }
        return 1
    }

    function external ircode check_loss_underflow() -> u64 {
        if self.load_total_assets() != (200000000 as u128) { return 30 }
        if self.load_total_shares() != (1000000000 as u128) { return 31 }
        if self.load_cash() != (200000000 as u128) { return 32 }
        if self.load_invested() != (0 as u128) { return 33 }
        if self.calc_share_price() != (2000 as u128) { return 34 }
        return 1
    }

    function external ircode check_rounding_dust() -> u64 {
        if self.load_total_assets() != (0 as u128) { return 40 }
        if self.load_total_shares() != (0 as u128) { return 41 }
        if self.load_cash() != (0 as u128) { return 42 }
        if self.load_invested() != (0 as u128) { return 43 }
        if self.load_role_shares("dust") != (0 as u128) { return 44 }
        return 1
    }

    function external ircode check_withdraw_redeposit() -> u64 {
        if self.load_role_shares("A") != (0 as u128) { return 45 }
        if self.load_role_shares("B") != (2000000000 as u128) { return 46 }
        if self.load_total_assets() != (2000000000 as u128) { return 47 }
        if self.load_total_shares() != (2000000000 as u128) { return 48 }
        if self.load_cash() != (2000000000 as u128) { return 49 }
        if self.load_invested() != (0 as u128) { return 50 }
        if self.calc_share_price() != (10000 as u128) { return 51 }
        if self.load_u128("last_withdraw") != (1000000000 as u128) { return 52 }
        return 1
    }

    function external ircode check_rollback_baseline() -> u64 {
        if self.load_total_assets() != (1000000000 as u128) { return 50 }
        if self.load_total_shares() != (1000000000 as u128) { return 51 }
        if self.load_role_shares("fee") != (0 as u128) { return 52 }
        if self.calc_share_price() != (10000 as u128) { return 53 }
        return 1
    }

    function add_cash_assets(zhu: u128) -> u32 {
        var cash = self.load_cash()
        var total_assets = self.load_total_assets()
        self.save_cash(cash + zhu)
        self.save_total_assets(total_assets + zhu)
        return 0
    }

    function deposit_role(role: bytes, zhu: u128) -> u32 {
        var total_shares = self.load_total_shares()
        var total_assets = self.load_total_assets()

        var shares = 0 as u128
        if total_shares == 0 || total_assets == 0 {
            shares = zhu
        } else {
            shares = zhu * (total_shares + (VIRTUAL_SHARES as u128)) / (total_assets + (VIRTUAL_ASSETS as u128))
        }
        assert shares > 0

        self.mint_shares(role, shares)
        self.add_cash_assets(zhu)
        return 0
    }

    function apply_profit(profit: u128) -> u32 {
        assert profit > 0
        var total_assets = self.load_total_assets() + profit
        var invested = self.load_invested() + profit
        self.save_total_assets(total_assets)
        self.save_invested(invested)

        var total_shares = self.load_total_shares()
        var fee_assets = profit * (PERFORMANCE_FEE as u128) / (PRECISION as u128)
        if fee_assets > 0 && total_shares > 0 {
            var denom = total_assets - fee_assets
            assert denom > 0
            var fee_shares = fee_assets * total_shares / denom
            assert fee_shares > 0
            self.mint_shares("fee", fee_shares)
        }
        return 0
    }

    function withdraw_accounting(role: bytes, shares: u128) -> u128 {
        assert shares > 0
        var user_shares = self.load_role_shares(role)
        assert user_shares >= shares

        var total_shares = self.load_total_shares()
        var total_assets = self.load_total_assets()
        assert total_shares > 0 && total_assets > 0
        var assets = shares * total_assets / total_shares
        assert assets > 0

        var cash = self.load_cash()
        var invested = self.load_invested()
        if assets > cash {
            var need = assets - cash
            assert invested >= need
            invested = invested - need
            cash = cash + need
            self.save_invested(invested)
        }

        self.save_cash(cash - assets)
        self.save_total_assets(total_assets - assets)
        self.save_total_shares(total_shares - shares)
        self.save_role_shares(role, user_shares - shares)
        self.save_u128("last_withdraw", assets)
        return assets
    }

    function rounding_dust_cycle() -> u32 {
        self.deposit_role("dust", 1 as u128)
        var shares = self.load_role_shares("dust")
        var out = self.withdraw_accounting("dust", shares)
        assert out == (1 as u128)
        return 0
    }

    function mint_shares(role: bytes, shares: u128) -> u32 {
        var current = self.load_role_shares(role)
        self.save_role_shares(role, current + shares)
        var total = self.load_total_shares()
        self.save_total_shares(total + shares)
        return 0
    }

    function calc_share_price() -> u128 {
        var total_shares = self.load_total_shares()
        if total_shares == 0 {
            return PRECISION as u128
        }
        return self.load_total_assets() * (PRECISION as u128) / total_shares
    }

    function role_key(role: bytes) -> bytes {
        return role ++ "_shares"
    }

    function load_role_shares(role: bytes) -> u128 {
        return self.load_u128(self.role_key(role))
    }

    function save_role_shares(role: bytes, shares: u128) -> u32 {
        self.save_u128(self.role_key(role), shares)
        return 0
    }

    function load_total_assets() -> u128 {
        return self.load_u128("total_assets")
    }

    function save_total_assets(amount: u128) -> u32 {
        self.save_u128("total_assets", amount)
        return 0
    }

    function load_total_shares() -> u128 {
        return self.load_u128("total_shares")
    }

    function save_total_shares(shares: u128) -> u32 {
        self.save_u128("total_shares", shares)
        return 0
    }

    function load_cash() -> u128 {
        return self.load_u128("cash")
    }

    function save_cash(amount: u128) -> u32 {
        self.save_u128("cash", amount)
        return 0
    }

    function load_invested() -> u128 {
        return self.load_u128("invested")
    }

    function save_invested(amount: u128) -> u32 {
        self.save_u128("invested", amount)
        return 0
    }

    function load_u128(key: bytes) -> u128 {
        var val = storage_load(key)
        if val is nil {
            return 0
        }
        return val as u128
    }

    function save_u128(key: bytes, value: u128) -> u32 {
        if value > 0 {
            var old = storage_load(key)
            if old is nil {
                storage_new(key, value as bytes, 100)
            } else {
                storage_edit(key, value as bytes)
            }
        } else {
            storage_del(key)
        }
        return 0
    }
}
"#
    .to_string()
}

fn v4_reenter_attacker_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V4VaultReenterAttacker {
    library [
        V: {{V4StrategyVault}}
    ]

    abstract PayableHAC(from_addr: address, hacash: bytes) {
        var old = storage_load("callback_count")
        var next = 1 as u64
        if old is not nil {
            next = (old as u64) + 1
        }
        if old is nil {
            storage_new("callback_count", next, 100)
        } else {
            storage_edit("callback_count", next)
        }

        V:withdraw_role("attacker", 1 as u128)
        return 0
    }

    function external ircode callback_count() -> u64 {
        var val = storage_load("callback_count")
        if val is nil {
            return 0
        }
        return val as u64
    }
}
"#
    .to_string()
}

fn vault_contracts() -> Vec<ContractSource> {
    vec![make_contract_source(VAULT, &v4_strategy_vault_contract())]
}

fn reenter_contracts() -> Vec<ContractSource> {
    vec![
        make_contract_source(VAULT, &v4_strategy_vault_contract()),
        make_contract_source(ATTACKER, &v4_reenter_attacker_contract()),
    ]
}

fn deploy_steps(contract_name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {}", contract_name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {} deployment", contract_name),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {} deployment", contract_name),
        },
    ]
}

fn call_vault(description: &str, fit_body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: MAIN_PASSWORD.to_string(),
        fee: TX_FEE.to_string(),
        gas_max: V4_VAULT_GAS_MAX,
        lib_bindings: vec![("Vault".to_string(), VAULT.to_string())],
        fit_body,
    }
}

fn verify_tx_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn expect_step_failure(description: &str, step: TestStep) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: None,
        step: Box::new(step),
    }
}

fn sandbox_eq(contract: &str, function: &str, params: &str, expected: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: format!("Query {}.{}", contract, function),
            contract_key: contract.to_string(),
            function: function.to_string(),
            params: params.to_string(),
        },
        TestStep::Verify {
            description: format!("Expect {}.{} = {}", contract, function, expected),
            assertion: Assertion::ReturnEquals {
                expected: expected.to_string(),
            },
        },
    ]
}

fn sandbox_check(function: &str, expected: &str, description: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: format!("Query {}", function),
            contract_key: VAULT.to_string(),
            function: function.to_string(),
            params: "".to_string(),
        },
        TestStep::Verify {
            description: description.to_string(),
            assertion: Assertion::ReturnEquals {
                expected: expected.to_string(),
            },
        },
    ]
}

fn cycle_fit_body() -> String {
    r#"
var vault = address_ptr(1)

Vault.prepare_deposit("A")
transfer_hac_to(vault, zhu_to_hac(1000000000 as u64))
assert Vault.shares_of("A") == (1000000000 as u128)

Vault.strategy_invest(800000000 as u64)
assert Vault.get_total_assets() == (1000000000 as u128)
assert Vault.get_cash() == (200000000 as u128)
assert Vault.get_invested() == (800000000 as u128)

Vault.prepare_deposit("B")
transfer_hac_to(vault, zhu_to_hac(1000000000 as u64))
assert Vault.shares_of("B") == (1000000000 as u128)
assert Vault.get_total_shares() == (2000000000 as u128)

Vault.report_profit(200000000 as u64)
assert Vault.shares_of("fee") == (18348623 as u128)
assert Vault.get_total_assets() == (2200000000 as u128)
assert Vault.get_share_price() == (10900 as u128)

Vault.report_loss(500000000 as u64)
assert Vault.get_total_assets() == (1700000000 as u128)
assert Vault.get_share_price() == (8422 as u128)

var aout = Vault.withdraw_role("A", 500000000 as u128)
assert aout == (421136363 as u64)
transfer_hac_from(vault, zhu_to_hac(aout))
Vault.finish_withdraw()

var bshares = Vault.shares_of("B")
var bout = Vault.withdraw_role("B", bshares)
assert bout == (842272728 as u64)
transfer_hac_from(vault, zhu_to_hac(bout))
Vault.finish_withdraw()

var fshares = Vault.shares_of("fee")
var fout = Vault.withdraw_role("fee", fshares)
assert fout == (15454544 as u64)
transfer_hac_from(vault, zhu_to_hac(fout))
Vault.finish_withdraw()

assert Vault.check_cycle() == (1 as u64)
return 0
"#
    .to_string()
}

fn first_donation_attack_fit_body() -> String {
    r#"
var vault = address_ptr(1)

Vault.prepare_deposit("A")
transfer_hac_to(vault, zhu_to_hac(1 as u64))

Vault.prepare_donation()
transfer_hac_to(vault, zhu_to_hac(1000000000 as u64))

Vault.prepare_deposit("B")
transfer_hac_to(vault, zhu_to_hac(1000000000 as u64))
assert Vault.shares_of("B") >= (400000000 as u128)

var aout = Vault.withdraw_role("A", 1 as u128)
assert aout <= (5 as u64)
transfer_hac_from(vault, zhu_to_hac(aout))
Vault.finish_withdraw()

assert Vault.check_first_donation_attack() == (1 as u64)
return 0
"#
    .to_string()
}

fn loss_underflow_fit_body() -> String {
    r#"
var vault = address_ptr(1)

Vault.prepare_deposit("A")
transfer_hac_to(vault, zhu_to_hac(1000000000 as u64))
Vault.strategy_invest(800000000 as u64)

Vault.report_loss(900000000 as u64)
assert Vault.check_loss_underflow() == (1 as u64)
return 0
"#
    .to_string()
}

fn rounding_dust_fit_body() -> String {
    r#"
Vault.run_rounding_dust_once()
return 0
"#
    .to_string()
}

fn withdraw_redeposit_fit_body() -> String {
    r#"
var vault = address_ptr(1)

Vault.prepare_deposit("A")
transfer_hac_to(vault, zhu_to_hac(1000000000 as u64))
var ash = Vault.shares_of("A")
assert ash == (1000000000 as u128)

var aout = Vault.withdraw_role("A", ash)
assert aout == (1000000000 as u64)
transfer_hac_from(vault, zhu_to_hac(aout))
Vault.finish_withdraw()

assert Vault.shares_of("A") == (0 as u128)
assert Vault.get_total_assets() == (0 as u128)
assert Vault.get_total_shares() == (0 as u128)
assert Vault.get_cash() == (0 as u128)
assert Vault.get_invested() == (0 as u128)

Vault.prepare_deposit("B")
transfer_hac_to(vault, zhu_to_hac(2000000000 as u64))
assert Vault.shares_of("B") == (2000000000 as u128)
assert Vault.get_share_price() == (10000 as u128)
assert Vault.check_withdraw_redeposit() == (1 as u64)
return 0
"#
    .to_string()
}

fn strategy_fail_setup_fit_body() -> String {
    r#"
var vault = address_ptr(1)
Vault.prepare_deposit("A")
transfer_hac_to(vault, zhu_to_hac(1000000000 as u64))
assert Vault.check_rollback_baseline() == (1 as u64)
return 0
"#
    .to_string()
}

fn strategy_fail_fit_body() -> String {
    r#"
Vault.report_profit_then_fail(200000000 as u64)
return 0
"#
    .to_string()
}

fn withdraw_reenter_setup_fit_body() -> String {
    r#"
var vault = address_ptr(1)
Vault.prepare_deposit("attacker")
transfer_hac_to(vault, zhu_to_hac(1000000 as u64))
assert Vault.shares_of("attacker") == (1000000 as u128)
return 0
"#
    .to_string()
}

fn withdraw_reenter_attack_fit_body() -> String {
    r#"
var vault = address_ptr(1)
var attacker = address_ptr(2)
var out = Vault.withdraw_role("attacker", 1000000 as u128)
transfer_hac_from_to(vault, attacker, zhu_to_hac(out))
Vault.finish_withdraw()
return 0
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    let mut cycle_steps = deploy_steps(VAULT);
    cycle_steps.push(call_vault(
        "Run profit/loss/fee/withdraw strategy cycle",
        cycle_fit_body(),
    ));
    cycle_steps.push(TestStep::MintBlock {
        description: "Mint strategy cycle transaction".to_string(),
    });
    cycle_steps.push(verify_tx_success("Strategy cycle tx succeeded"));
    cycle_steps.extend(sandbox_check(
        "check_cycle",
        "1",
        "Cycle share/accounting invariant holds",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.VAULT.STRATEGY.CYCLE",
            "Vault strategy profit/loss cycle",
            "A/B deposits, strategy invest, profit fee-share mint, loss, partial/full withdrawals",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vault_contracts(),
        steps: cycle_steps,
    }));

    let mut donation_steps = deploy_steps(VAULT);
    donation_steps.push(call_vault(
        "Run first depositor donation-inflation attack",
        first_donation_attack_fit_body(),
    ));
    donation_steps.push(TestStep::MintBlock {
        description: "Mint donation attack transaction".to_string(),
    });
    donation_steps.push(verify_tx_success("Donation attack guard tx succeeded"));
    donation_steps.extend(sandbox_check(
        "check_first_donation_attack",
        "1",
        "Donation cannot zero-dilute B or enrich first depositor",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.VAULT.FIRST_DONATION_ATTACK",
            "Vault first donation attack",
            "First depositor 1 zhu, direct donation, B deposit, attacker withdraw check",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vault_contracts(),
        steps: donation_steps,
    }));

    let mut reenter_steps = deploy_steps(VAULT);
    reenter_steps.extend(deploy_steps(ATTACKER));
    reenter_steps.push(TestStep::CallContractFitsh {
        description: "Seed attacker shares before reentry attempt".to_string(),
        password: MAIN_PASSWORD.to_string(),
        fee: TX_FEE.to_string(),
        gas_max: V4_VAULT_GAS_MAX,
        lib_bindings: vec![
            ("Vault".to_string(), VAULT.to_string()),
            ("Attacker".to_string(), ATTACKER.to_string()),
        ],
        fit_body: withdraw_reenter_setup_fit_body(),
    });
    reenter_steps.push(TestStep::MintBlock {
        description: "Mint attacker share seed".to_string(),
    });
    reenter_steps.push(TestStep::MintBlockDrain {
        description: "Drain after attacker share seed".to_string(),
    });
    reenter_steps.push(expect_step_failure(
        "Withdraw callback reentry is rejected atomically",
        TestStep::CallContractFitsh {
            description: "Withdraw to attacker contract, whose PayableHAC reenters vault"
                .to_string(),
            password: MAIN_PASSWORD.to_string(),
            fee: TX_FEE.to_string(),
            gas_max: V4_VAULT_GAS_MAX,
            lib_bindings: vec![
                ("Vault".to_string(), VAULT.to_string()),
                ("Attacker".to_string(), ATTACKER.to_string()),
            ],
            fit_body: withdraw_reenter_attack_fit_body(),
        },
    ));
    reenter_steps.extend(sandbox_eq(
        VAULT,
        "shares_of",
        "0x61747461636b6572:bytes",
        "1000000",
    ));
    reenter_steps.extend(sandbox_eq(VAULT, "get_total_assets", "", "1000000"));
    reenter_steps.extend(sandbox_eq(VAULT, "get_total_shares", "", "1000000"));
    reenter_steps.extend(sandbox_eq(VAULT, "get_cash", "", "1000000"));
    reenter_steps.extend(sandbox_eq(ATTACKER, "callback_count", "", "0"));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.VAULT.WITHDRAW_REENTER",
            "Vault withdraw reentry",
            "Withdraw to attacker contract; callback attempts a second withdraw while guard is active",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: reenter_contracts(),
        steps: reenter_steps,
    }));

    let mut loss_steps = deploy_steps(VAULT);
    loss_steps.push(call_vault(
        "Report loss larger than invested assets",
        loss_underflow_fit_body(),
    ));
    loss_steps.push(TestStep::MintBlock {
        description: "Mint loss clamp transaction".to_string(),
    });
    loss_steps.push(verify_tx_success("Loss underflow clamp tx succeeded"));
    loss_steps.extend(sandbox_check(
        "check_loss_underflow",
        "1",
        "Loss clamps to invested assets without underflow",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.VAULT.LOSS_UNDERFLOW",
            "Vault loss underflow guard",
            "Strategy loss greater than invested assets clamps safely and share price falls",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vault_contracts(),
        steps: loss_steps,
    }));

    let mut withdraw_steps = deploy_steps(VAULT);
    withdraw_steps.push(call_vault(
        "Withdraw all shares and deposit again from a clean vault",
        withdraw_redeposit_fit_body(),
    ));
    withdraw_steps.push(TestStep::MintBlock {
        description: "Mint withdraw/redeposit transaction".to_string(),
    });
    withdraw_steps.push(verify_tx_success("Withdraw/redeposit tx succeeded"));
    withdraw_steps.extend(sandbox_check(
        "check_withdraw_redeposit",
        "1",
        "Full withdraw resets accounting so next deposit uses first-deposit shares",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.VAULT.WITHDRAW.1",
            "Vault full withdraw then redeposit",
            "Withdraw all shares to zero state, then deposit again and assert first-deposit accounting",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vault_contracts(),
        steps: withdraw_steps,
    }));

    let mut dust_steps = deploy_steps(VAULT);
    for i in 0..20 {
        let cycle_no = i + 1;
        dust_steps.push(call_vault(
            &format!("Run dust deposit/withdraw accounting cycle {}", cycle_no),
            rounding_dust_fit_body(),
        ));
        dust_steps.push(TestStep::MintBlock {
            description: format!("Mint rounding dust transaction {}", cycle_no),
        });
        dust_steps.push(verify_tx_success(&format!(
            "Rounding dust tx {} succeeded",
            cycle_no
        )));
        dust_steps.push(TestStep::MintBlockDrain {
            description: format!("Drain after rounding dust transaction {}", cycle_no),
        });
    }
    dust_steps.extend(sandbox_check(
        "check_rounding_dust",
        "1",
        "20 dust cycles leave no shares/assets behind",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.VAULT.ROUNDING_DUST",
            "Vault rounding dust",
            "Run 20 one-zhu accounting round trips and assert no rounding farm/dust residue",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vault_contracts(),
        steps: dust_steps,
    }));

    let mut rollback_steps = deploy_steps(VAULT);
    rollback_steps.push(call_vault(
        "Seed rollback baseline before strategy failure",
        strategy_fail_setup_fit_body(),
    ));
    rollback_steps.push(TestStep::MintBlock {
        description: "Mint rollback baseline seed".to_string(),
    });
    rollback_steps.push(TestStep::MintBlockDrain {
        description: "Drain after rollback baseline seed".to_string(),
    });
    rollback_steps.extend(sandbox_check(
        "check_rollback_baseline",
        "1",
        "Rollback baseline is clean before failing strategy report",
    ));
    rollback_steps.push(expect_step_failure(
        "Strategy report writes profit/fee state and then fails",
        call_vault(
            "Strategy report writes profit/fee state and then fails",
            strategy_fail_fit_body(),
        ),
    ));
    rollback_steps.extend(sandbox_check(
        "check_rollback_baseline",
        "1",
        "Failing strategy report leaves baseline accounting unchanged",
    ));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.VAULT.STRATEGY_FAIL_ROLLBACK",
            "Vault strategy failure rollback",
            "Harvest/report writes profit and fee shares before throwing; tx must fail atomically",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vault_contracts(),
        steps: rollback_steps,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [&str; 7] = [
        "V4.FLOW.VAULT.STRATEGY.CYCLE",
        "V4.FLOW.VAULT.FIRST_DONATION_ATTACK",
        "V4.FLOW.VAULT.WITHDRAW_REENTER",
        "V4.FLOW.VAULT.LOSS_UNDERFLOW",
        "V4.VAULT.WITHDRAW.1",
        "V4.FLOW.VAULT.ROUNDING_DUST",
        "V4.FLOW.VAULT.STRATEGY_FAIL_ROLLBACK",
    ];

    #[test]
    fn registers_expected_v4_vault_strategy_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }

    #[test]
    fn fitsh_sources_compile() {
        if let Err(err) = crate::testing::compile_fitsh_snippet(&v4_strategy_vault_contract()) {
            panic!("strategy vault contract should compile: {:?}", err);
        }

        let attacker = v4_reenter_attacker_contract()
            .replace("{{V4StrategyVault}}", "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS");
        if let Err(err) = crate::testing::compile_fitsh_snippet(&attacker) {
            panic!("reentry attacker contract should compile: {:?}", err);
        }
    }

    fn assert_fit_body_compiles(label: &str, libs: &[(&str, &str)], body: String) {
        let lib_src = libs
            .iter()
            .enumerate()
            .map(|(idx, (name, addr))| format!("lib {} = {}: {}", name, idx + 1, addr))
            .collect::<Vec<_>>()
            .join("\n");
        let full = format!("{}\n{}", lib_src, body);
        let ircode = vm::lang::lang_to_ircode(&full, &mainnet::params::address_policy())
            .unwrap_or_else(|err| panic!("{} lang_to_ircode failed: {:?}", label, err));
        vm::ir::convert_ir_to_bytecode(&ircode)
            .unwrap_or_else(|err| panic!("{} convert_ir_to_bytecode failed: {:?}", label, err));
    }

    #[test]
    fn scenario_fit_bodies_compile() {
        const VAULT_ADDR: &str = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
        const ATTACKER_ADDR: &str = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";

        let vault_libs = [("Vault", VAULT_ADDR)];
        assert_fit_body_compiles("cycle", &vault_libs, cycle_fit_body());
        assert_fit_body_compiles(
            "first_donation_attack",
            &vault_libs,
            first_donation_attack_fit_body(),
        );
        assert_fit_body_compiles("loss_underflow", &vault_libs, loss_underflow_fit_body());
        assert_fit_body_compiles(
            "withdraw_redeposit",
            &vault_libs,
            withdraw_redeposit_fit_body(),
        );
        assert_fit_body_compiles("rounding_dust", &vault_libs, rounding_dust_fit_body());
        assert_fit_body_compiles(
            "strategy_fail_setup",
            &vault_libs,
            strategy_fail_setup_fit_body(),
        );
        assert_fit_body_compiles("strategy_fail", &vault_libs, strategy_fail_fit_body());
        assert_fit_body_compiles(
            "withdraw_reenter_setup",
            &[("Vault", VAULT_ADDR), ("Attacker", ATTACKER_ADDR)],
            withdraw_reenter_setup_fit_body(),
        );
        assert_fit_body_compiles(
            "withdraw_reenter_attack",
            &[("Vault", VAULT_ADDR), ("Attacker", ATTACKER_ADDR)],
            withdraw_reenter_attack_fit_body(),
        );
    }
}
