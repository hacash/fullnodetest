fn deploy_base_transfer() {

    let adr1 = addr("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9");

    let mut acts: Vec<ActionRef> = vec![];
    acts.push(std::sync::Arc::new(TransferHacTo::new(adr1, Amount::mei(2000))));
    acts.push(std::sync::Arc::new(TransferSatTo::new(adr1, Satoshi::from(100_00000000))));

    deploy_tx(trs_2(acts, "4:244"));

}
