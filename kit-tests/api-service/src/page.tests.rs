#[test]
fn chain_page_includes_tip_in_the_exact_byte_budget() {
    let item = json!({"name":"汉字\n\""});
    let expected = json!({"ret":0,"latest_height":1,"list":[item],"next_cursor":"99:9"});
    let bytes = hacash_api::encoded_len(&expected);
    assert!(Page::new(1, bytes - 1)
        .push(item.clone(), json!("99:9"))
        .is_err());
    let mut p = Page::new(1, bytes);
    assert!(p.is_empty());
    assert!(p.push(item, json!("99:9")).unwrap());
    assert_eq!(p.len(), 1);
    let Output::Json(v) = p.finish_at(json!("100:0")).unwrap() else {
        panic!()
    };
    assert_eq!(v, expected);
}
