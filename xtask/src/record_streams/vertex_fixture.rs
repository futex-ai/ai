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
        let aliases = Redactor::new(project_numbers(recording));
        let sanitize = |text: &str| aliases.text(&sanitize_text(text, redactor));
        let project_path = format!("/projects/{}/", self.project);
        let fixture_path = format!("/projects/{FIXTURE_PROJECT}/");
        if let Some(base_url) = &mut recording.base_url {
            *base_url = base_url.replacen(&project_path, &fixture_path, 1);
        }
        for exchange in &mut recording.exchanges {
            let request = &mut exchange.request;
            request.url = request.url.replacen(&project_path, &fixture_path, 1);
            for value in request.headers.values_mut() {
                *value = sanitize(value);
            }
            if let Some(RecordedBody::Json(body)) = &mut request.body {
                *body = sanitize_json(body, &sanitize);
            }

            match &mut exchange.response {
                RecordedResponse::Json { headers, body, .. } => {
                    sanitize_headers(headers, &sanitize);
                    *body = sanitize_json(body, &sanitize);
                }
                RecordedResponse::Sse {
                    headers, events, ..
                } => {
                    sanitize_headers(headers, &sanitize);
                    for event in events {
                        event.event = event.event.as_deref().map(&sanitize);
                        event.data = match serde_json::from_str(&event.data) {
                            Ok(data) => sanitize_json(&data, &sanitize).to_string(),
                            Err(_) => sanitize(&event.data),
                        };
                    }
                }
                RecordedResponse::Failure { headers, .. } => {
                    if let Some(headers) = headers {
                        sanitize_headers(headers, &sanitize);
                    }
                }
                RecordedResponse::Bytes { headers, .. } => {
                    sanitize_headers(headers, &sanitize);
                }
            }
        }
    }
}

fn project_numbers(recording: &ScenarioRecording) -> Vec<String> {
    let mut numbers = Vec::new();
    for exchange in &recording.exchanges {
        let RecordedResponse::Json { body, .. } = &exchange.response else {
            continue;
        };
        let text = body.to_string();
        for prefix in ["projects/", "?project=", "&project=", "in project "] {
            let ids = text
                .split(prefix)
                .skip(1)
                .map(|suffix| &suffix[..project_id_len(suffix)])
                .filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()));
            numbers.extend(ids.map(str::to_owned));
        }
    }
    numbers
}

fn sanitize_headers(headers: &mut JsonHttpHeaders, sanitize: &dyn Fn(&str) -> String) {
    let mut sanitized = JsonHttpHeaders::new();
    for (name, value) in headers.as_raw() {
        if sanitize(name.as_str()) != name.as_str() {
            continue;
        }
        let text = String::from_utf8_lossy(value.as_bytes());
        let redacted = sanitize(&text);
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

fn sanitize_json(value: &Value, sanitize: &dyn Fn(&str) -> String) -> Value {
    match value {
        Value::String(text) => Value::String(sanitize(text)),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| sanitize_json(item, sanitize))
                .collect(),
        ),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| (sanitize(key), sanitize_json(value, sanitize)))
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
        let id_len = project_id_len(part);
        sanitized.push_str("projects/");
        if id_len != 0 {
            sanitized.push_str(FIXTURE_PROJECT);
        }
        sanitized.push_str(&part[id_len..]);
    }
    sanitized
}

fn project_id_len(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        .count()
}
