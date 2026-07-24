use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ObservabilityConfig {
    pub service_name: String,
    pub environment: String,
    pub log_level: String,
    pub log_format: LogFormat,
    /// Empty means "do not export traces" (OTLP exporter stays disabled).
    pub otlp_endpoint: String,
    pub http_host: String,
    pub http_port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    Json,
    Text,
}

impl Default for ObservabilityConfig {
    fn default() -> Self {
        Self {
            service_name: "quant-engine".to_string(),
            environment: "development".to_string(),
            log_level: "info".to_string(),
            log_format: LogFormat::Json,
            otlp_endpoint: String::new(),
            http_host: "0.0.0.0".to_string(),
            http_port: 8081,
        }
    }
}

impl ObservabilityConfig {
    pub fn http_bind_address(&self) -> String {
        format!("{}:{}", self.http_host, self.http_port)
    }
}
