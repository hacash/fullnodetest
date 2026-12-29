#[cfg(test)]
mod tests {
    use crate::{Amount, JSONFormater, Json};

    #[test]
    fn writer_uses_the_amount_unit() {
        let fmt = JSONFormater {
            unit: "zhu".to_owned(),
            ..Default::default()
        };
        let mut out = Json::with_formater(fmt);
        out.field("fee", &Amount::from("1:244").unwrap());
        out.finish();
        assert_eq!(out.to_string(), "{\"fee\":\"10000\"}");
    }
}
