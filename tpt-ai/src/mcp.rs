use crate::config::AIConfig;
use crate::provider::{
    AIProvider, AnalysisResult, CompletionRequest, CompletionResponse, ProviderError,
};

/// Client for Model Context Protocol (MCP) servers.
///
/// MCP defines a JSON-RPC based protocol for tool use. This client sends
/// `completion`/`analyze`/`generate` as MCP tool calls. The server is
/// expected to implement the corresponding handlers.
pub struct MCPClient {
    endpoint: String,
    model: String,
    api_key: Option<String>,
}

impl MCPClient {
    pub fn new(config: &AIConfig) -> Result<Self, ProviderError> {
        Ok(Self {
            endpoint: config.endpoint.trim_end_matches('/').to_string(),
            model: config.model.clone(),
            api_key: config.api_key.clone(),
        })
    }

    fn send_tool_call(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, ProviderError> {
        let url = format!("{}/mcp/v1", self.endpoint);

        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": tool_name,
                "arguments": arguments,
            }
        });

        let mut req = ureq::post(&url).set("Content-Type", "application/json");

        if let Some(key) = &self.api_key {
            req = req.set("Authorization", &format!("Bearer {key}"));
        }

        let resp = req.send_json(body).map_err(|e| match e {
            ureq::Error::Status(status, resp) => {
                let body = resp.into_string().unwrap_or_default();
                ProviderError::Http { status: status.into(), body }
            }
            other => ProviderError::RequestFailed(other.to_string()),
        })?;

        let val: serde_json::Value =
            resp.into_json().map_err(|e| ProviderError::InvalidResponse(e.to_string()))?;

        // MCP returns {"result": {"content": [{"type": "text", "text": "..."}]}}
        let text = val["result"]["content"][0]["text"].as_str().unwrap_or("");

        serde_json::from_str(text).or_else(|_| Ok(serde_json::json!({"text": text})))
    }
}

impl AIProvider for MCPClient {
    fn name(&self) -> &str {
        "mcp"
    }

    fn complete(&self, request: &CompletionRequest) -> Result<CompletionResponse, ProviderError> {
        let val = self.send_tool_call(
            "completion",
            serde_json::json!({
                "model": &self.model,
                "context": &request.context,
                "prompt": &request.prompt,
                "max_tokens": request.max_tokens.unwrap_or(4096),
                "temperature": request.temperature.unwrap_or(0.3),
            }),
        )?;

        let text = val["text"].as_str().unwrap_or("").to_string();

        Ok(CompletionResponse { text, usage: None, model: Some(self.model.clone()) })
    }

    fn analyze(&self, code: &str) -> Result<AnalysisResult, ProviderError> {
        let val = self.send_tool_call(
            "analyze",
            serde_json::json!({
                "model": &self.model,
                "code": code,
            }),
        )?;

        serde_json::from_value(val).map_err(|e| ProviderError::InvalidResponse(e.to_string()))
    }

    fn generate(&self, spec: &str) -> Result<String, ProviderError> {
        let val = self.send_tool_call(
            "generate",
            serde_json::json!({
                "model": &self.model,
                "spec": spec,
            }),
        )?;

        Ok(val["text"].as_str().unwrap_or("").to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_creation() {
        let config = AIConfig {
            enabled: true,
            endpoint: "http://localhost:3000".into(),
            model: "custom-model".into(),
            api_key: None,
            ..Default::default()
        };
        let client = MCPClient::new(&config).unwrap();
        assert_eq!(client.name(), "mcp");
    }
}
