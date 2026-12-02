//! Project sanitization for replayable Vertex AI recording files.

use ai_testkit::storage::ScenarioRecording;
use json_http::{
    JsonHttpHeaders,
    test_support::{RecordedBody, RecordedResponse, Redactor},
};
use serde_json::Value;

const FIXTURE_PROJECT: &str = "vertex-test";

/// Replaces the live project path with a stable synthetic project path.
pub(super) struct VertexFixture {
    project: String,
}

impl VertexFixture {
    /// Holds the validated Cloud project for sanitizing recorded traffic.
    pub(super) fn new(project: String) -> Self {
        Self { project }
    }

    /// Preserves the route and removes the project and credentials from saved content.
    pub(super) fn sanitize(&self, recording: &mut ScenarioRecording, redactor: &Redactor) {
        let project_path = format!("/projects/{}/", self.project);
        let fixture_path = format!("/projects/{FIXTURE_PROJECT}/");
        if let Some(base_url) = &mut recording.base_url {
            *base_url = base_url.replacen(&project_path, &fixture_path, 1);
        }
        for exchange in &mut recording.exchanges {
            let request = &mut exchange.request;
            request.url = request.url.replacen(&project_path, &fixture_path, 1);
            if let Some(RecordedBody::Json(body)) = &mut request.body {
                *body = sanitize_json(body, redactor);
            }

            match &mut exchange.response {
                RecordedResponse::Json { headers, body, .. } => {
                    self.sanitize_headers(headers, redactor);
                    *body = sanitize_json(body, redactor);
                }
                RecordedResponse::Sse {
                    headers, events, ..
                } => {
                    self.sanitize_headers(headers, redactor);
                    for event in events {
                        event.event = event
                            .event
                            .as_ref()
                            .map(|name| sanitize_text(name, redactor));
                        event.data = match serde_json::from_str(&event.data) {
                            Ok(data) => sanitize_json(&data, redactor).to_string(),
                            Err(_) => sanitize_text(&event.data, redactor),
                        };
                    }
                }
                RecordedResponse::Failure { headers, .. } => {
                    if let Some(headers) = headers {
                        self.sanitize_headers(headers, redactor);
                    }
                }
                RecordedResponse::Bytes { headers, .. } => {
                    self.sanitize_headers(headers, redactor);
                }
            }
        }
    }

    fn sanitize_headers(&self, headers: &mut JsonHttpHeaders, redactor: &Redactor) {
        let mut sanitized = JsonHttpHeaders::new();
        for (name, value) in headers.as_raw() {
            if name.as_str().contains(&self.project) {
                continue;
            }
            let text = String::from_utf8_lossy(value.as_bytes());
            let redacted = sanitize_text(&text, redactor);
            let value = if redacted != text {
                let Ok(value) = redacted.parse() else {
                    continue;
                };
                value
            } else {
                value.clone()
            };
            sanitized.as_raw_mut().append(name.clone(), value);
        }
        *headers = sanitized;
    }
}

fn sanitize_json(value: &Value, redactor: &Redactor) -> Value {
    match value {
        Value::String(text) => Value::String(sanitize_text(text, redactor)),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| sanitize_json(item, redactor))
                .collect(),
        ),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| (sanitize_text(key, redactor), sanitize_json(value, redactor)))
                .collect(),
        ),
        value => value.clone(),
    }
}

fn sanitize_text(text: &str, redactor: &Redactor) -> String {
    let text = redactor.text(text);
    let mut parts = text.split("projects/");
    let mut sanitized = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let id_len = part
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
            .count();
        sanitized.push_str("projects/");
        if id_len != 0 {
            sanitized.push_str(FIXTURE_PROJECT);
        }
        sanitized.push_str(&part[id_len..]);
    }
    sanitized
}
