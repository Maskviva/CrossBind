use std::sync::OnceLock;

static ENABLED: OnceLock<bool> = OnceLock::new();

pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        let raw = std::env::var("CROSSBIND_DIAG").unwrap_or_default();
        matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

pub fn disconnect_reason(body: &[u8]) -> Option<i32> {
    bedrock_protocol::Reader::new(body).read_varint().ok()
}
