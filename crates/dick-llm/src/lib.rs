//! OpenAI-compatible async LLM client with SSE streaming, proxy/relay fallback,
//! and offline degradable fallback when no API key is configured.

use std::time::Duration;

use dick_rp::prompt::ChatMessage;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LlmError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("api error ({status}): {body}")]
    Api { status: u16, body: String },
    #[error("stream aborted")]
    Aborted,
}

#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub proxy: Option<String>,
    pub relay_base: Option<String>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub stop: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ChatReq<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stop: &'a Vec<String>,
}

#[derive(Debug, Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
}

#[derive(Debug, Deserialize)]
struct StreamDelta {
    #[serde(default)]
    content: Option<String>,
}

pub struct LlmClient {
    http: Client,
}

impl LlmClient {
    pub fn new(proxy: Option<&str>) -> Result<Self, LlmError> {
        let mut builder = Client::builder().timeout(Duration::from_secs(90));
        if let Some(p) = proxy.filter(|s| !s.trim().is_empty()) {
            if let Ok(pr) = reqwest::Proxy::all(p) {
                builder = builder.proxy(pr);
            }
        }
        Ok(Self { http: builder.build()? })
    }

    /// Streams completion deltas into `on_delta`. Returns full concatenated text.
    /// Falls back gracefully to an offline message if `api_key` is empty and no local endpoint is used.
    pub async fn stream_chat<F>(
        &self,
        cfg: &LlmConfig,
        messages: &[ChatMessage],
        mut on_delta: F,
    ) -> Result<String, LlmError>
    where
        F: FnMut(&str) -> bool,
    {
        let is_local = cfg.base_url.contains("127.0.0.1") || cfg.base_url.contains("localhost");
        if cfg.api_key.trim().is_empty() && !is_local {
            let offline = "（当前未配置 API Key，已进入离线降级模式。请在设置中填入 Key 或连接本地 Ollama。）";
            let _ = on_delta(offline);
            return Ok(offline.to_string());
        }

        match self.stream_once(&cfg.base_url, cfg, messages, &mut on_delta).await {
            Ok(txt) => Ok(txt),
            Err(err) => {
                if let Some(relay) = cfg.relay_base.as_deref().filter(|r| !r.trim().is_empty()) {
                    return self.stream_once(relay, cfg, messages, &mut on_delta).await;
                }
                Err(err)
            }
        }
    }

    async fn stream_once<F>(
        &self,
        base_url: &str,
        cfg: &LlmConfig,
        messages: &[ChatMessage],
        on_delta: &mut F,
    ) -> Result<String, LlmError>
    where
        F: FnMut(&str) -> bool,
    {
        let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
        let body = ChatReq {
            model: &cfg.model,
            messages,
            stream: true,
            temperature: cfg.temperature,
            top_p: cfg.top_p,
            stop: &cfg.stop,
        };

        let mut req = self.http.post(&url).json(&body);
        if !cfg.api_key.trim().is_empty() {
            req = req.bearer_auth(&cfg.api_key);
        }

        let resp = req.send().await?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(LlmError::Api {
                status: status.as_u16(),
                body: text,
            });
        }

        let mut full = String::new();
        let mut buf = String::new();
        let mut stream = resp.bytes_stream();

        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            buf.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(pos) = buf.find('\n') {
                let line = buf[..pos].trim().to_string();
                buf.drain(..=pos);
                if let Some(data) = line.strip_prefix("data:") {
                    let data = data.trim();
                    if data == "[DONE]" {
                        return Ok(full);
                    }
                    if let Ok(parsed) = serde_json::from_str::<StreamChunk>(data) {
                        for choice in parsed.choices {
                            if let Some(delta) = choice.delta.content {
                                full.push_str(&delta);
                                if !on_delta(&delta) {
                                    return Err(LlmError::Aborted);
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(full)
    }
}
