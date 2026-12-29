#[test]
fn database_sync_requires_explicit_opt_in() {
    for (text, expected) in [
        ("", false),
        ("[database]\nsync = false\n", false),
        ("[database]\nsync = true\n", true),
    ] {
        let mut ini = Ini::parse(text).unwrap();
        assert_eq!(storage(ini.take("database")).unwrap().sync, expected);
    }
}
