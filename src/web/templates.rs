const TEST_LIST_TEMPLATE: &str = include_str!("templates/case_list.html");
const TEST_LIST_CSS: &str = include_str!("templates/case_list.css");

const TEST_DETAIL_TEMPLATE: &str = include_str!("templates/case_detail.html");
const TEST_DETAIL_CSS: &str = include_str!("templates/case_detail.css");
const FITSH_HIGHLIGHT_JS: &str = include_str!("templates/fitsh_highlight.js");

const USER_DEPLOY_TEMPLATE: &str = include_str!("templates/user_deploy.html");
const USER_DEPLOY_CSS: &str = include_str!("templates/user_deploy.css");

pub fn test_list_page() -> String {
    TEST_LIST_TEMPLATE
        .replace("__TEST_LIST_CSS__", TEST_LIST_CSS)
        .replace("__FITSH_HIGHLIGHT_JS__", FITSH_HIGHLIGHT_JS)
}

pub fn test_detail_page(test_id: &str) -> String {
    let test_id_json = serde_json::to_string(test_id).unwrap_or_else(|_| "\"\"".to_string());
    TEST_DETAIL_TEMPLATE
        .replace("__TEST_DETAIL_CSS__", TEST_DETAIL_CSS)
        .replace("__FITSH_HIGHLIGHT_JS__", FITSH_HIGHLIGHT_JS)
        .replace("__TEST_ID__", &test_id_json)
}

pub fn user_deploy_page() -> String {
    USER_DEPLOY_TEMPLATE.replace("__USER_DEPLOY_CSS__", USER_DEPLOY_CSS)
}
