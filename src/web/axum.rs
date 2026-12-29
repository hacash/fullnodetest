use axum::{
    Router,
    body::Bytes,
    extract::{Path, Query},
    http::{HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use std::collections::HashMap;
use std::path::{Component, Path as FsPath, PathBuf};

use super::{ApiRequest, ApiResponse};
use crate::wire::Builder;
use crate::wire::curtimes;
use field::{AddrOrList, Address, Amount, Encode};
use sys::Account;

fn request(query: HashMap<String, String>, body: Bytes) -> ApiRequest {
    ApiRequest {
        query,
        body: body.to_vec(),
        ..ApiRequest::default()
    }
}

fn response(value: ApiResponse) -> Response {
    let status = StatusCode::from_u16(value.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = Response::new(value.body.into());
    *response.status_mut() = status;
    for (name, value) in value.headers {
        if let (Ok(name), Ok(value)) = (
            header::HeaderName::try_from(name),
            HeaderValue::try_from(value),
        ) {
            response.headers_mut().insert(name, value);
        }
    }
    response
}

async fn list_api(Query(query): Query<HashMap<String, String>>) -> Response {
    response(crate::web::api::test_list_response(request(
        query,
        Bytes::new(),
    )))
}

async fn detail_api(Query(query): Query<HashMap<String, String>>) -> Response {
    response(crate::web::api::test_detail_response(request(
        query,
        Bytes::new(),
    )))
}

async fn detail_api_legacy(Path(test_id): Path<String>) -> Response {
    let mut query = HashMap::new();
    query.insert("test_id".to_owned(), test_id);
    response(crate::web::api::test_detail_response(request(
        query,
        Bytes::new(),
    )))
}

async fn results_api() -> Response {
    response(crate::web::api::results_response(ApiRequest::default()))
}

async fn status_api() -> Response {
    response(crate::web::api::status_response(ApiRequest::default()))
}

async fn clear_api() -> Response {
    response(crate::web::api::clear_results_response(
        ApiRequest::default(),
    ))
}

async fn deploy_info_api() -> Response {
    response(crate::web::api::deploy_info_response(ApiRequest::default()))
}

async fn compile_api(body: Bytes) -> Response {
    response(crate::web::api::compile_deploy_response(request(
        HashMap::new(),
        body,
    )))
}

async fn submit_api(body: Bytes) -> Response {
    response(crate::web::api::submit_deploy_response(request(
        HashMap::new(),
        body,
    )))
}

fn fullnode_base() -> String {
    crate::automation::config::local_api_base_from_ini(
        &crate::automation::config::resolve_config_path(),
    )
}

async fn proxy_get(url: String) -> Response {
    match reqwest::Client::builder().no_proxy().build() {
        Ok(client) => match client.get(url).send().await {
            Ok(reply) => {
                let status = reply.status();
                let content_type = reply.headers().get(reqwest::header::CONTENT_TYPE).cloned();
                match reply.bytes().await {
                    Ok(body) => {
                        let mut response = Response::new(body.into());
                        *response.status_mut() = StatusCode::from_u16(status.as_u16())
                            .unwrap_or(StatusCode::BAD_GATEWAY);
                        if let Some(value) =
                            content_type.and_then(|v| v.to_str().ok().map(str::to_owned))
                        {
                            if let Ok(value) = HeaderValue::from_str(&value) {
                                response.headers_mut().insert(header::CONTENT_TYPE, value);
                            }
                        }
                        response
                    }
                    Err(error) => response(ApiResponse::err(502, &error.to_string())),
                }
            }
            Err(error) => response(ApiResponse::err(502, &error.to_string())),
        },
        Err(error) => response(ApiResponse::err(500, &error.to_string())),
    }
}

async fn proxy_post(url: String, body: Bytes) -> Response {
    match reqwest::Client::builder().no_proxy().build() {
        Ok(client) => match client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await
        {
            Ok(reply) => {
                let status = reply.status();
                let content_type = reply.headers().get(reqwest::header::CONTENT_TYPE).cloned();
                match reply.bytes().await {
                    Ok(body) => {
                        let mut response = Response::new(body.into());
                        *response.status_mut() = StatusCode::from_u16(status.as_u16())
                            .unwrap_or(StatusCode::BAD_GATEWAY);
                        if let Some(value) =
                            content_type.and_then(|v| v.to_str().ok().map(str::to_owned))
                        {
                            if let Ok(value) = HeaderValue::from_str(&value) {
                                response.headers_mut().insert(header::CONTENT_TYPE, value);
                            }
                        }
                        response
                    }
                    Err(error) => response(ApiResponse::err(502, &error.to_string())),
                }
            }
            Err(error) => response(ApiResponse::err(502, &error.to_string())),
        },
        Err(error) => response(ApiResponse::err(500, &error.to_string())),
    }
}

async fn sandbox_api(body: Bytes) -> Response {
    let input: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(error) => return response(ApiResponse::json(
            serde_json::json!({"success":false,"error":format!("invalid JSON body: {}", error)})
                .to_string(),
        )),
    };
    let contract = input
        .get("contract_address")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let function = input
        .get("function_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let params = input
        .get("params")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .or_else(|| {
            input.get("args").and_then(|v| v.as_array()).map(|args| {
                args.iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            })
        })
        .unwrap_or_default();
    if contract.is_empty() || function.is_empty() {
        return response(ApiResponse::json(serde_json::json!({"success":false,"error":"contract_address and function_name are required"}).to_string()));
    }
    let mut url = format!(
        "{}contract/call?address={}&function={}&params={}",
        fullnode_base(),
        urlencoding::encode(contract),
        urlencoding::encode(function),
        urlencoding::encode(&params)
    );
    if let Some(gas) = input.get("gas_max").and_then(|v| v.as_u64()) {
        url.push_str(&format!("&gas_max={}", gas));
    }
    proxy_get(url).await
}

async fn estimate_gas_api(body: Bytes) -> Response {
    proxy_post(format!("{}contract/simulate", fullnode_base()), body).await
}

async fn txcall_api(body: Bytes) -> Response {
    let input: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(error) => return response(ApiResponse::json(
            serde_json::json!({"success":false,"error":format!("invalid JSON body: {}", error)})
                .to_string(),
        )),
    };
    let contract = input
        .get("contract_address")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let function = input
        .get("function_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if contract.is_empty()
        || function.is_empty()
        || !function
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return response(ApiResponse::json(serde_json::json!({"success":false,"error":"valid contract_address and function_name are required"}).to_string()));
    }
    let params = input
        .get("params")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let assert_expr = input
        .get("assert_expr")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let script = if assert_expr.is_empty() {
        format!(
            "lib Target = 1: {}\nvar r = Target.{}({})\nreturn r\n",
            contract, function, params
        )
    } else {
        format!(
            "lib Target = 1: {}\nvar r = Target.{}({})\nassert {}\nreturn 0\n",
            contract, function, params, assert_expr
        )
    };
    let ircode = match vm::lang::lang_to_ircode(&script, &mainnet::params::address_policy()) {
        Ok(ircode) => ircode,
        Err(error) => return response(ApiResponse::json(serde_json::json!({"success":false,"error":format!("maincall compile failed: {:?}", error),"maincall_fitsh":script}).to_string())),
    };
    let bytecode = match vm::ir::convert_ir_to_bytecode(&ircode) {
        Ok(bytecode) => bytecode,
        Err(error) => return response(ApiResponse::json(serde_json::json!({"success":false,"error":format!("maincall bytecode failed: {:?}", error),"maincall_fitsh":script}).to_string())),
    };
    let contract_addr = match Address::from_readable(contract, mainnet::params::address_policy().context()).and_then(|a| vm::ContractAddress::from_addr(a,&mainnet::params::address_policy())) {
        Ok(address) => address,
        Err(error) => return response(ApiResponse::json(serde_json::json!({"success":false,"error":format!("invalid contract address: {}", error),"maincall_fitsh":script}).to_string())),
    };
    let account = Account::create_by_password("123457").expect("built-in test account");
    let main = Address::from(*account.address());
    let mut tx = Builder::standard_by(3, main, Amount::from("8:244").unwrap(), curtimes())
        .expect("type-3 transaction");
    tx.set_addrlist(match AddrOrList::from_list(vec![main, contract_addr.to_addr()]) {
        Ok(value) => value,
        Err(error) => return response(ApiResponse::json(
            serde_json::json!({"success":false,"error":format!("address list failed: {}", error)})
                .to_string(),
        )),
    }).unwrap();
    let action = match crate::wire::main_call(bytecode) {
        Ok(action) => action,
        Err(error) => return response(ApiResponse::json(serde_json::json!({"success":false,"error":format!("maincall action failed: {}", error)}).to_string())),
    };
    tx.push_action(mainnet::Action::ContractMainCall(action))
        .unwrap();
    tx.set_gas_max(
        input
            .get("gas_max")
            .and_then(|v| v.as_u64())
            .unwrap_or(64)
            .min(255) as u8,
    )
    .expect("standard transaction");
    if let Err(error) = tx.fill_sign_account(&account, &mainnet::params::address_policy()) {
        return response(ApiResponse::json(
            serde_json::json!({"success":false,"error":format!("signing failed: {}", error)})
                .to_string(),
        ));
    }
    let tx = tx.build();
    let tx_json = serde_json::json!({"hex": hex::encode(tx.encode())}).to_string();
    let client = match reqwest::blocking::Client::builder().no_proxy().build() {
        Ok(client) => client,
        Err(error) => {
            return response(ApiResponse::json(
                serde_json::json!({"success":false,"error":error.to_string()}).to_string(),
            ));
        }
    };
    let base = fullnode_base();
    let submit = match client.post(format!("{}submit/transaction?encoding=raw&only_insert_txpool=true", base)).body(tx.encode()).send().and_then(|r| r.text()) {
        Ok(body) => body,
        Err(error) => return response(ApiResponse::json(serde_json::json!({"success":false,"error":format!("submit failed: {}","{}".to_string()+&error.to_string()),"tx_json":tx_json,"maincall_fitsh":script}).to_string())),
    };
    let submit_value: serde_json::Value = serde_json::from_str(&submit).unwrap_or_default();
    if submit_value.get("ret").and_then(|v| v.as_i64()) == Some(1)
        || submit_value.get("err").is_some()
    {
        return response(ApiResponse::json(serde_json::json!({"success":false,"error":submit,"tx_json":tx_json,"maincall_fitsh":script}).to_string()));
    }
    let mint = crate::mining::mine_block(&base);
    let latest = client
        .get(format!("{}latest", base))
        .send()
        .and_then(|r| r.text())
        .unwrap_or_default();
    let height = serde_json::from_str::<serde_json::Value>(&latest)
        .ok()
        .and_then(|v| v.get("height").and_then(|h| h.as_u64()));
    let (success, mint_error) = match &mint {
        Ok(_) => (true, serde_json::Value::Null),
        Err(e) => (false, serde_json::json!(e)),
    };
    let tx_id = submit_value
        .get("data")
        .and_then(|v| v.get("id"))
        .or_else(|| submit_value.get("id"))
        .and_then(|v| v.as_str());
    response(ApiResponse::json(serde_json::json!({"success":success,"error":mint_error,"tx_id":tx_id,"tx_json":tx_json,"block_height":height,"maincall_fitsh":script}).to_string()))
}

async fn list_page() -> Html<String> {
    Html(crate::web::templates::test_list_page())
}

async fn detail_page(Query(query): Query<HashMap<String, String>>) -> Html<String> {
    Html(crate::web::templates::test_detail_page(
        query
            .get("test_id")
            .or_else(|| query.get("id"))
            .map(String::as_str)
            .unwrap_or(""),
    ))
}

async fn detail_page_legacy(Path(test_id): Path<String>) -> Html<String> {
    Html(crate::web::templates::test_detail_page(&test_id))
}

async fn user_deploy_page() -> Html<String> {
    Html(crate::web::templates::user_deploy_page())
}

async fn static_asset(Path(path): Path<String>) -> Result<impl IntoResponse, StatusCode> {
    let relative = sanitize_relative_path(&path).ok_or(StatusCode::BAD_REQUEST)?;
    for root in asset_roots() {
        let candidate = root.join(&relative);
        if !candidate.exists() {
            continue;
        }
        let canonical_root = root
            .canonicalize()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let canonical_file = candidate
            .canonicalize()
            .map_err(|_| StatusCode::NOT_FOUND)?;
        if !canonical_file.starts_with(&canonical_root) {
            return Err(StatusCode::FORBIDDEN);
        }
        if !canonical_file.is_file() {
            return Err(StatusCode::NOT_FOUND);
        }
        let content_type = content_type_for_path(&canonical_file);
        let bytes = std::fs::read(&canonical_file).map_err(|_| StatusCode::NOT_FOUND)?;
        return Ok(([(header::CONTENT_TYPE, content_type)], bytes));
    }
    Err(StatusCode::NOT_FOUND)
}

fn asset_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            roots.push(parent.join("web_assets"));
        }
    }
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web_assets");
    if !roots.iter().any(|root| root == &source) {
        roots.push(source);
    }
    roots
}

fn sanitize_relative_path(raw: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    for component in FsPath::new(raw).components() {
        match component {
            Component::Normal(value) => path.push(value),
            _ => return None,
        }
    }
    (!path.as_os_str().is_empty()).then_some(path)
}

fn content_type_for_path(path: &FsPath) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        _ => "application/octet-stream",
    }
}

pub fn router() -> Router {
    Router::new()
        .route("/", get(list_page))
        .route("/tests", get(list_page))
        .route("/tests/detail", get(detail_page))
        .route("/tests/detail/:test_id", get(detail_page_legacy))
        .route("/tests/user_deploy", get(user_deploy_page))
        .route("/tests/static/*path", get(static_asset))
        .route("/tests/api/list", get(list_api))
        .route("/tests/api/detail", get(detail_api))
        .route("/tests/api/detail/:test_id", get(detail_api_legacy))
        .route("/tests/api/status", get(status_api))
        .route("/tests/api/results", get(results_api))
        .route("/tests/api/clear", post(clear_api))
        .route("/tests/api/deploy/info", get(deploy_info_api))
        .route("/tests/api/deploy/compile", post(compile_api))
        .route("/tests/api/deploy/submit", post(submit_api))
        .route("/tests/api/deploy/sandbox", post(sandbox_api))
        .route("/tests/api/deploy/txcall", post(txcall_api))
        .route("/tests/api/vm/estimate_gas", post(estimate_gas_api))
        .route("/tests/api/vm/simulate_high_gas", post(estimate_gas_api))
}

pub fn serve(port: u16) {
    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("[Web] runtime build failed: {error}");
                return;
            }
        };
        runtime.block_on(async move {
            let address = format!("127.0.0.1:{port}");
            let listener = match tokio::net::TcpListener::bind(&address).await {
                Ok(listener) => listener,
                Err(error) => {
                    eprintln!("[Web] bind {address} failed: {error}");
                    return;
                }
            };
            eprintln!("[Web] listening on http://{address}");
            if let Err(error) = axum::serve(listener, router()).await {
                eprintln!("[Web] server failed: {error}");
            }
        });
    });
}
