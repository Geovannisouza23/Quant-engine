use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct GrpcConfig {
    pub host: String,
    pub port: u16,
    pub max_message_size_bytes: usize,
    pub request_timeout_secs: u64,
    pub tls_enabled: bool,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub mtls_client_ca_path: Option<String>,
}

impl Default for GrpcConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 50051,
            max_message_size_bytes: 8 * 1024 * 1024,
            request_timeout_secs: 5,
            tls_enabled: false,
            tls_cert_path: None,
            tls_key_path: None,
            mtls_client_ca_path: None,
        }
    }
}

impl GrpcConfig {
    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
