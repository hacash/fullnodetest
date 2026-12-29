pub mod api;
pub mod axum;
pub mod templates;

#[derive(Default)]
pub(crate) struct ApiRequest {
    query: std::collections::HashMap<String,String>,
    body: Vec<u8>,
}
impl ApiRequest {
    fn query(&self, name: &str) -> Option<&str> {
        self.query.get(name).map(String::as_str)
    }
}
pub(crate) struct ApiResponse {
    status: u16,
    body: String,
    headers: Vec<(String,String)>,
}
impl ApiResponse {
    fn err(status: u16, message: &str) -> Self {
        Self { status, ..Self::json(serde_json::json!({"ret":1, "err":message}).to_string()) }
    }
    fn json(body: String) -> Self {
        Self { status: 200, body, headers: vec![("content-type".into(),"application/json".into())] }
    }
}
