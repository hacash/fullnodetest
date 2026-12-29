#![forbid(unsafe_code)]
pub mod contract;
pub mod local_node;

#[cfg(test)]
mod tests {
    /// A unique throwaway directory under the OS temp dir (std only).
    pub(super) fn temp_data_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "desktop-test-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ))
    }

}
