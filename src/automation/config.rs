use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AutoTestConfig {
    pub auto_test_enabled: bool,

    pub test_categories: Vec<String>,

    pub test_priorities: Vec<String>,

    pub test_expected: Option<String>,

    pub test_ids: Vec<String>,

    pub only_failed: bool,

    pub api_base: String,

    pub test_delay_ms: u64,

    pub generate_report: bool,

    pub report_path: String,

    pub auto_exit: bool,

    pub auto_exit_delay_ms: u64,
}

impl Default for AutoTestConfig {
    fn default() -> Self {
        Self {
            auto_test_enabled: false,
            test_categories: vec![],
            test_priorities: vec![],
            test_expected: None,
            test_ids: vec![],
            only_failed: false,
            api_base: "http://127.0.0.1:8088/".to_string(),
            test_delay_ms: 0,
            generate_report: true,
            report_path: "target/test_reports/test_report.html".to_string(),
            auto_exit: false,
            auto_exit_delay_ms: 3000,
        }
    }
}

impl AutoTestConfig {
    pub fn from_ini(ini_path: &str) -> Self {
        let mut config = Self::default();

        if !Path::new(ini_path).exists() {
            return config;
        }

        let content = match fs::read_to_string(ini_path) {
            Ok(c) => c,
            Err(_) => return config,
        };

        let values = parse_ini_section(&content, "autotest");
        let server_port = parse_server_port(&content).unwrap_or(8088);
        config.api_base = build_local_api_base(server_port);

        if let Some(v) = values.get("enabled") {
            config.auto_test_enabled = v == "true" || v == "1" || v == "yes";
        }

        if let Some(v) = values.get("categories") {
            config.test_categories = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }

        if let Some(v) = values.get("priorities") {
            config.test_priorities = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }

        if let Some(v) = values.get("expected") {
            let v = v.trim();
            config.test_expected = if v.is_empty() {
                None
            } else {
                Some(v.to_string())
            };
        }

        if let Some(v) = values.get("test_ids") {
            config.test_ids = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }

        if let Some(v) = values.get("only_failed") {
            config.only_failed = v == "true" || v == "1" || v == "yes";
        }

        if let Some(v) = values.get("api_base") {
            config.api_base = normalize_api_base(v);
        }

        if let Some(v) = values.get("delay_ms") {
            config.test_delay_ms = v.parse().unwrap_or(0);
        }

        if let Some(v) = values.get("generate_report") {
            config.generate_report = v == "true" || v == "1" || v == "yes";
        }

        if let Some(v) = values.get("report_path") {
            config.report_path = normalize_report_path(v);
        }

        if let Some(v) = values.get("auto_exit") {
            config.auto_exit = v == "true" || v == "1" || v == "yes";
        }

        if let Some(v) = values.get("auto_exit_delay_ms") {
            config.auto_exit_delay_ms = v.parse().unwrap_or(3000);
        }

        config.report_path = normalize_report_path(&config.report_path);
        config
    }

    pub fn should_run(&self) -> bool {
        self.auto_test_enabled
    }
}

pub fn resolve_config_path() -> String {
    if let Ok(path) = std::env::var("FULLNODETEST_CONFIG") {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let exe_path = parent.join("fullnodetest.config.ini");
        if exe_path.exists() {
            return exe_path.to_string_lossy().into_owned();
        }
    }

    let cwd_path = PathBuf::from("./fullnodetest.config.ini");
    if cwd_path.exists() {
        return cwd_path.to_string_lossy().into_owned();
    }

    cwd_path.to_string_lossy().into_owned()
}

pub fn local_api_base_from_ini(ini_path: &str) -> String {
    let default = build_local_api_base(8088);
    let content = match fs::read_to_string(ini_path) {
        Ok(content) => content,
        Err(_) => return default,
    };
    build_local_api_base(parse_server_port(&content).unwrap_or(8088))
}

fn parse_ini_section(content: &str, section_name: &str) -> HashMap<String, String> {
    let mut result = HashMap::new();
    let mut in_section = false;
    let target_section = format!("[{}]", section_name);

    for line in content.lines() {
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') {
            in_section = line.to_lowercase() == target_section.to_lowercase();
            continue;
        }

        if in_section && let Some(pos) = line.find('=') {
            let key = line[..pos].trim().to_lowercase();
            let value = line[pos + 1..].trim().to_string();
            result.insert(key, value);
        }
    }

    result
}

fn parse_server_port(content: &str) -> Option<u16> {
    let values = parse_ini_section(content, "server");
    values
        .get("listen_port")
        .or_else(|| values.get("listen"))
        .and_then(|value| value.parse().ok())
}

fn build_local_api_base(port: u16) -> String {
    format!("http://127.0.0.1:{}/", port)
}

fn normalize_api_base(api_base: &str) -> String {
    let trimmed = api_base.trim();
    if trimmed.is_empty() {
        build_local_api_base(8088)
    } else if trimmed.ends_with('/') {
        trimmed.to_string()
    } else {
        format!("{}/", trimmed)
    }
}

fn normalize_report_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return "target/test_reports/test_report.html".to_string();
    }
    let p = Path::new(trimmed);
    if p.is_absolute() {
        return trimmed.to_string();
    }
    let normalized = trimmed.trim_start_matches("./");
    if normalized.starts_with("target/") {
        normalized.to_string()
    } else {
        format!("target/{}", normalized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ini_section() {
        let content = r#"
[server]
port = 8088

[autotest]
enabled = true
clear_data = false
categories = Opcode, Permission
delay_ms = 200
"#;

        let values = parse_ini_section(content, "autotest");

        assert_eq!(values.get("enabled"), Some(&"true".to_string()));
        assert_eq!(values.get("clear_data"), Some(&"false".to_string()));
        assert_eq!(
            values.get("categories"),
            Some(&"Opcode, Permission".to_string())
        );
        assert_eq!(values.get("delay_ms"), Some(&"200".to_string()));
    }

    #[test]
    fn test_normalize_report_path_to_target() {
        assert_eq!(
            normalize_report_path("./test_report.html"),
            "target/test_report.html"
        );
        assert_eq!(
            normalize_report_path("target/test_reports/out.html"),
            "target/test_reports/out.html"
        );
    }

    #[test]
    fn test_server_listen_becomes_default_api_base() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("fullnodetest-config-{}.ini", std::process::id()));

        fs::write(
            &path,
            r#"
[server]
listen_port = 18088

[autotest]
enabled = true
"#,
        )
        .unwrap();

        let config = AutoTestConfig::from_ini(path.to_str().unwrap());
        assert_eq!(config.api_base, "http://127.0.0.1:18088/");

        let _ = fs::remove_file(path);
    }

    #[test]
    fn test_api_base_keeps_explicit_override() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!(
            "fullnodetest-config-override-{}.ini",
            std::process::id()
        ));

        fs::write(
            &path,
            r#"
[server]
listen_port = 18088

[autotest]
enabled = true
api_base = http://127.0.0.1:19090
"#,
        )
        .unwrap();

        let config = AutoTestConfig::from_ini(path.to_str().unwrap());
        assert_eq!(config.api_base, "http://127.0.0.1:19090/");

        let _ = fs::remove_file(path);
    }
}

pub(crate) fn simulation_server(path: &str) -> sys::Ret<server::http::ServerConfig> {
    let ini = fs::read_to_string(path).map_err(|e| sys::errf!("read {path}: {e}"))?;
    Ok(server::http::ServerConfig {
        enable: true,
        debug_routes: true,
        listen_ip: std::net::Ipv4Addr::LOCALHOST.into(),
        listen_port: parse_server_port(&ini).unwrap_or(8088),
        ..Default::default()
    })
}

pub(crate) fn history_blocks(path: &str) -> sys::Ret<u64> {
    let ini = fs::read_to_string(path).map_err(|e| sys::errf!("read {path}: {e}"))?;
    let values = parse_ini_section(&ini, "simulation");
    match values.get("history_blocks") {
        None => Ok(0),
        Some(value) => value
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|_| sys::err("invalid [simulation] history_blocks")),
    }
}

pub(crate) fn miner_reward(path: &str) -> sys::Ret<field::Address> {
    let ini = fs::read_to_string(path).map_err(|e| sys::errf!("read {path}: {e}"))?;
    let values = parse_ini_section(&ini, "miner");
    let value = values
        .get("reward")
        .map(String::as_str)
        .unwrap_or("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9");
    field::Address::from_readable(
        value.split(';').next().unwrap_or_default().trim(),
        mainnet::params::address_policy().context(),
    )
}
