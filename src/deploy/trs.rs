fn deploy_base_transfer() {

    let adr1 = addr("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9");

    let mut acts: Vec<ActionRef> = vec![];
    acts.push(ActionRef::TransferHacTo(TransferHacTo::new(adr1.into(), Amount::mei(2000))));
    acts.push(ActionRef::TransferSatTo(TransferSatTo::new(adr1.into(), Satoshi::from(100_00000000))));

    deploy_tx(trs_2(acts, "4:244"));

}
