#[test]
fn page_budget_matches_escaped_utf8_and_cursor() {
    let item = json!({"name":"汉字\n\""});
    let envelope = json!({"ret":0,"list":[],"next_cursor":null});
    let bytes = encoded_len(&json!({"ret":0,"list":[item],"next_cursor":"99:9"}));
    assert!(Page::with_response(envelope.clone(), bytes - 1)
        .push(item.clone(), json!("99:9"))
        .is_err());
    let mut p = Page::with_response(envelope, bytes);
    assert!(p.push(item, json!("99:9")).unwrap());
    let Output::Json(v) = p.finish_at(json!("100:0")).unwrap() else {
        panic!()
    };
    assert_eq!(v["next_cursor"], "99:9");
    assert_eq!(v.to_string().len(), bytes);
}
