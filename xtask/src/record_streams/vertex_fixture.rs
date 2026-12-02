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

    /// Preserves the route and removes Cloud project references from saved content.
    pub(super) fn sanitize(&self, recording: &mut ScenarioRecording) {
        let aliases =
            Redactor::new(std::iter::once(self.project.clone()).chain(project_numbers(recording)));
        let sanitize = |text: &str| sanitize_text(text, &aliases);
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
                sanitize_request_body(body, &sanitize);
            }

            match &mut exchange.response {
                RecordedResponse::Json { headers, body, .. } => {
                    sanitize_headers(headers, &sanitize);
                    sanitize_json(body, &sanitize);
                }
                RecordedResponse::Sse {
                    headers, events, ..
                } => {
                    sanitize_headers(headers, &sanitize);
                    for event in events {
                        event.event = event.event.as_deref().map(&sanitize);
                        if let Ok(mut data) = serde_json::from_str::<Value>(&event.data) {
                            sanitize_stream_chunk(&mut data, &sanitize);
                            event.data = data.to_string();
                        } else {
                            event.data = sanitize(&event.data);
                        }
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
        match &exchange.response {
            RecordedResponse::Json { body, .. } => {
                collect_project_numbers(&body.to_string(), &mut numbers);
            }
            RecordedResponse::Sse { events, .. } => {
                for event in events {
                    if let Ok(chunk) = serde_json::from_str::<Value>(&event.data)
                        && let Some(error) = chunk.get("error")
                    {
                        collect_project_numbers(&error.to_string(), &mut numbers);
                    }
                }
            }
            _ => {}
        }
    }
    numbers
}

fn collect_project_numbers(text: &str, numbers: &mut Vec<String>) {
    for prefix in ["projects/", "?project=", "&project=", "in project "] {
        let ids = text
            .split(prefix)
            .skip(1)
            .map(|suffix| &suffix[..project_id_len(suffix)])
            .filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()));
        numbers.extend(ids.map(str::to_owned));
    }
}

fn sanitize_headers(headers: &mut JsonHttpHeaders, sanitize: &dyn Fn(&str) -> String) {
    let mut sanitized = JsonHttpHeaders::new();
    for (name, value) in headers.as_raw() {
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

fn sanitize_json(value: &mut Value, sanitize: &dyn Fn(&str) -> String) {
    match value {
        Value::String(text) => *text = sanitize(text),
        Value::Array(items) => {
            for item in items {
                sanitize_json(item, sanitize);
            }
        }
        Value::Object(object) => {
            for value in object.values_mut() {
                sanitize_json(value, sanitize);
            }
        }
        _ => {}
    }
}

fn sanitize_request_body(body: &mut Value, sanitize: &dyn Fn(&str) -> String) {
    let Some(contents) = body.get_mut("contents").and_then(Value::as_array_mut) else {
        return;
    };
    for content in contents {
        if content["role"] == "model" {
            sanitize_model_content(content, sanitize);
        }
    }
}

fn sanitize_stream_chunk(chunk: &mut Value, sanitize: &dyn Fn(&str) -> String) {
    for field in ["error", "promptFeedback"] {
        if let Some(value) = chunk.get_mut(field) {
            sanitize_json(value, sanitize);
        }
    }
    let Some(candidates) = chunk.get_mut("candidates").and_then(Value::as_array_mut) else {
        return;
    };
    for candidate in candidates {
        if let Some(content) = candidate.get_mut("content") {
            sanitize_model_content(content, sanitize);
        }
        if let Some(message) = candidate.get_mut("finishMessage") {
            sanitize_json(message, sanitize);
        }
    }
}

/// Shares substitutions between assistant output and its replay in a continuation.
fn sanitize_model_content(content: &mut Value, sanitize: &dyn Fn(&str) -> String) {
    let Some(parts) = content.get_mut("parts").and_then(Value::as_array_mut) else {
        return;
    };
    for part in parts {
        if let Some(text) = part.get_mut("text") {
            sanitize_json(text, sanitize);
        }
        if let Some(args) = part.pointer_mut("/functionCall/args") {
            sanitize_json(args, sanitize);
        }
    }
}

fn sanitize_text(text: &str, redactor: &Redactor) -> String {
    let mut parts = text.split("projects/");
    let mut sanitized = redactor.text(parts.next().unwrap_or_default());
    for part in parts {
        let id_len = project_id_len(part);
        sanitized.push_str("projects/");
        if id_len != 0 {
            sanitized.push_str(FIXTURE_PROJECT);
        }
        sanitized.push_str(&redactor.text(&part[id_len..]));
    }
    sanitized
}

fn project_id_len(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        .count()
}
