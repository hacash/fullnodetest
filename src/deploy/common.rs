#[allow(unused)]
fn addr(s: &str) -> Address {
    Address::from_readable(s).unwrap()
}

#[allow(unused)]
fn trs_ex(acts: Vec<ActionRef>, pass: &str, fee: &str) -> Box<dyn Transaction> {
    let acc = Account::create_by_password(pass).unwrap();
    let addr = Address::from(*acc.address());
    let fee = Amount::from(maybe!(fee.len()>0 ,fee, "8:244")).unwrap();
    let mut trs = StdTransaction::new_by(3, addr, fee, curtimes());
    for act in acts {
        trs.push_action_in(act);
    }

    trs.gas_max = Uint1::from(64);
    trs.fill_sign_account(&acc).unwrap();
    Box::new(trs)
}

#[allow(unused)]
fn trs_1(acts: Vec<ActionRef>, fee: &str) -> Box<dyn Transaction> {
    trs_ex(acts, "123456", fee)
}

#[allow(unused)]
fn trs_2(acts: Vec<ActionRef>, fee: &str) -> Box<dyn Transaction> {
    trs_ex(acts, "123457", fee)
}
