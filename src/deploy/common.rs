#[allow(unused)]
fn addr(s: &str) -> Address {
    Address::from_readable(s, mainnet::params::address_policy().context()).unwrap()
}

#[allow(unused)]
fn trs_ex(acts: Vec<ActionRef>, pass: &str, fee: &str) -> Transaction {
    let acc = Account::create_by_password(pass).unwrap();
    let addr = Address::from(*acc.address());
    let fee = Amount::from(if fee.is_empty() { "8:244" } else { fee }).unwrap();
    let mut trs = Builder::standard_by(3, addr, fee, curtimes()).expect("type-3 transaction");
    for act in acts {
        trs.push_action(act).unwrap();
    }

    trs.set_gas_max(64).expect("standard transaction");
    trs.fill_sign_account(&acc, &mainnet::params::address_policy())
        .unwrap();
    trs.build()
}

#[allow(unused)]
fn trs_1(acts: Vec<ActionRef>, fee: &str) -> Transaction {
    trs_ex(acts, "123456", fee)
}

#[allow(unused)]
fn trs_2(acts: Vec<ActionRef>, fee: &str) -> Transaction {
    trs_ex(acts, "123457", fee)
}
