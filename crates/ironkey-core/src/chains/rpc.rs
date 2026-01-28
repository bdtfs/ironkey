//! RPC client with retry and fallback support

use reqwest::Client;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::Duration;

use crate::Result;

/// JSON-RPC request structure
#[derive(Debug, Serialize)]
pub struct JsonRpcRequest<T> {
    pub jsonrpc: &'static str,
    pub method: String,
    pub params: T,
    pub id: u64,
}

impl<T> JsonRpcRequest<T> {
    pub fn new(method: &str, params: T) -> Self {
        Self {
            jsonrpc: "2.0",
            method: method.to_string(),
            params,
            id: 1,
        }
    }
}

/// JSON-RPC response structure
#[derive(Debug, Deserialize)]
pub struct JsonRpcResponse<T> {
    pub jsonrpc: String,
    pub result: Option<T>,
    pub error: Option<JsonRpcError>,
    pub id: u64,
}

/// JSON-RPC error structure
#[derive(Debug, Deserialize)]
pub struct JsonRpcError {
    pub code: i64,
    pub message: String,
}

/// RPC client with retry and fallback support
pub struct RpcClient {
    client: Client,
    urls: Vec<String>,
    timeout: Duration,
    max_retries: u32,
}

impl RpcClient {
    /// Create a new RPC client with the given URLs
    pub fn new(urls: Vec<String>) -> Self {
        Self {
            client: Client::new(),
            urls,
            timeout: Duration::from_secs(30),
            max_retries: 3,
        }
    }

    /// Create a new RPC client with URL template expansion
    /// Replaces `{{CHAINSTACK_API_KEY}}` placeholders with the provided API key
    pub fn with_chainstack_api_key(urls: Vec<String>, api_key: Option<&str>) -> Self {
        let expanded_urls = urls
            .into_iter()
            .filter_map(|url| {
                if url.contains("{{CHAINSTACK_API_KEY}}") {
                    // If URL requires API key but none provided, skip it
                    api_key.map(|key| url.replace("{{CHAINSTACK_API_KEY}}", key))
                } else {
                    Some(url)
                }
            })
            .collect();

        Self {
            client: Client::new(),
            urls: expanded_urls,
            timeout: Duration::from_secs(30),
            max_retries: 3,
        }
    }

    /// Set the request timeout
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Set the maximum number of retries
    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Get a reference to the underlying HTTP client
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Get the first (base) URL for direct requests
    pub fn base_url(&self) -> &str {
        self.urls.first().map(|s| s.as_str()).unwrap_or("")
    }

    /// Make a JSON-RPC call with retry and fallback
    pub async fn call<P: Serialize, R: DeserializeOwned>(
        &self,
        method: &str,
        params: P,
    ) -> Result<R> {
        let request = JsonRpcRequest::new(method, params);

        let mut last_error = None;

        // Try each URL with retries
        for url in &self.urls {
            for attempt in 0..self.max_retries {
                match self.do_request::<P, R>(url, &request).await {
                    Ok(result) => return Ok(result),
                    Err(e) => {
                        last_error = Some(e);
                        if attempt < self.max_retries - 1 {
                            // Exponential backoff
                            tokio::time::sleep(Duration::from_millis(100 * (1 << attempt))).await;
                        }
                    }
                }
            }
        }

        Err(last_error
            .unwrap_or_else(|| crate::Error::Network("No RPC URLs configured".to_string())))
    }

    /// Make a single request to a specific URL
    async fn do_request<P: Serialize, R: DeserializeOwned>(
        &self,
        url: &str,
        request: &JsonRpcRequest<P>,
    ) -> Result<R> {
        let response = self
            .client
            .post(url)
            .json(request)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|e| crate::Error::Network(format!("Request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(crate::Error::Network(format!(
                "HTTP error: {}",
                response.status()
            )));
        }

        let rpc_response: JsonRpcResponse<R> = response
            .json()
            .await
            .map_err(|e| crate::Error::Network(format!("Failed to parse response: {}", e)))?;

        if let Some(error) = rpc_response.error {
            return Err(crate::Error::Network(format!(
                "RPC error {}: {}",
                error.code, error.message
            )));
        }

        rpc_response
            .result
            .ok_or_else(|| crate::Error::Network("Empty RPC response".to_string()))
    }

    /// Make a REST API call (for non-JSON-RPC endpoints like Bitcoin/Solana)
    pub async fn get<R: DeserializeOwned>(&self, path: &str) -> Result<R> {
        let mut last_error = None;

        for url in &self.urls {
            let full_url = format!("{}{}", url.trim_end_matches('/'), path);

            for attempt in 0..self.max_retries {
                match self.do_get(&full_url).await {
                    Ok(result) => return Ok(result),
                    Err(e) => {
                        last_error = Some(e);
                        if attempt < self.max_retries - 1 {
                            tokio::time::sleep(Duration::from_millis(100 * (1 << attempt))).await;
                        }
                    }
                }
            }
        }

        Err(last_error
            .unwrap_or_else(|| crate::Error::Network("No RPC URLs configured".to_string())))
    }

    /// Make a single GET request
    async fn do_get<R: DeserializeOwned>(&self, url: &str) -> Result<R> {
        let response = self
            .client
            .get(url)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|e| crate::Error::Network(format!("Request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(crate::Error::Network(format!(
                "HTTP error: {}",
                response.status()
            )));
        }

        response
            .json()
            .await
            .map_err(|e| crate::Error::Network(format!("Failed to parse response: {}", e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_rpc_request_creation() {
        let request = JsonRpcRequest::new("eth_getBalance", vec!["0x123", "latest"]);
        assert_eq!(request.jsonrpc, "2.0");
        assert_eq!(request.method, "eth_getBalance");
        assert_eq!(request.id, 1);
    }

    #[test]
    fn test_rpc_client_creation() {
        let client = RpcClient::new(vec!["https://example.com".to_string()])
            .with_timeout(Duration::from_secs(10))
            .with_max_retries(5);

        assert_eq!(client.urls.len(), 1);
        assert_eq!(client.timeout, Duration::from_secs(10));
        assert_eq!(client.max_retries, 5);
    }

    #[test]
    fn test_chainstack_url_template_expansion() {
        let urls = vec![
            "https://nd-123-456-789.p2pify.com/{{CHAINSTACK_API_KEY}}".to_string(),
            "https://fallback.example.com".to_string(),
        ];

        // With API key provided, template URL should be expanded
        let client = RpcClient::with_chainstack_api_key(urls.clone(), Some("my-api-key"));
        assert_eq!(client.urls.len(), 2);
        assert_eq!(
            client.urls[0],
            "https://nd-123-456-789.p2pify.com/my-api-key"
        );
        assert_eq!(client.urls[1], "https://fallback.example.com");

        // Without API key, template URL should be filtered out
        let client = RpcClient::with_chainstack_api_key(urls, None);
        assert_eq!(client.urls.len(), 1);
        assert_eq!(client.urls[0], "https://fallback.example.com");
    }

    #[test]
    fn test_chainstack_empty_urls_when_no_key() {
        let urls = vec!["https://nd-123.p2pify.com/{{CHAINSTACK_API_KEY}}".to_string()];

        // Without API key, all template URLs are filtered out
        let client = RpcClient::with_chainstack_api_key(urls, None);
        assert!(client.urls.is_empty());
    }
}
