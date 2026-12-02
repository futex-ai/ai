//! Recorder uses the selected credentials and saves replayable exchanges.

use std::sync::Arc;

use ai_interface::ErrorKind;
use ai_testkit::{
    outcome::StepOutcome,
    provider::{Provider, ProviderModelFactory},
    runner::{ConformanceRunner, ScenarioRunner},
    scenario::Scenario,
    storage::RecordingSource,
};
use json_http::test_support::{RecordedBody, RecordedEvent, RecordedResponse, StreamEnd};
use serde_json::json;

use super::{
    RecordingSettings, RecordingSummary,
    recorder_test_support::{capture_recordings, rejection},
};

const KEY: &str = "sentinel-recorder-private-key";
const PROJECT: &str = "sentinel-cloud-project";
const PROJECT_NUMBER: &str = "123456789012";
const FIXTURE_URL: &str = "https://europe-west4-aiplatform.googleapis.com/v1/projects/vertex-test/locations/europe-west4/publishers/google";

#[tokio::test]
async fn writes_all_success_scenarios_and_preserves_errors_without_retries_or_secrets() {
    let settings = RecordingSettings::read(Provider::Openai, &|name| {
        assert_eq!(name, "RECORD_API_KEY");
        Some(KEY.to_owned())
    })
    .expect("OpenAI settings");
    let capture = capture_recordings(
        &settings,
        KEY,
        rejection(429, json!({"error": {"message": KEY}})),
    )
    .await;
    assert_eq!(capture.requests.len(), 5);
    assert_eq!(
        capture.summary,
        RecordingSummary {
            recorded: 4,
            failed: 1
        }
    );
    assert_eq!(
        capture
            .writes
            .iter()
            .map(|(provider, scenario, _)| (*provider, *scenario))
            .collect::<Vec<_>>(),
        Scenario::SUCCESS.map(|scenario| (Provider::Openai, scenario))
    );
    for (_, _, recording) in &capture.writes {
        assert_eq!(recording.source, RecordingSource::Recorded);
        assert_eq!(recording.base_url, None);
        assert!(
            !serde_json::to_string(recording)
                .expect("JSON")
                .contains(KEY)
        );
        assert_eq!(
            recording.exchanges[0]
                .request
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
                .map(|(_, value)| value.as_str()),
            Some("[redacted]")
        );
    }
    assert_eq!(
        capture.writes[0].2.exchanges[0].response,
        RecordedResponse::Json {
            headers: Default::default(),
            status: 429,
            body: json!({"error": {"message": "[redacted]"}})
        }
    );
}

#[tokio::test]
async fn records_vertex_with_separate_credentials_and_replays_a_sanitized_project() {
    let settings = vertex_settings(PROJECT);
    let echoed = format!("{PROJECT} {KEY} projects/{PROJECT_NUMBER}");
    let activation_page =
        "https://console.developers.google.com/apis/api/aiplatform.googleapis.com/overview";
    let activation_url = format!("{activation_page}?project={PROJECT_NUMBER}");
    let error_body = json!({
        "error": {
            "code": 403,
            "status": "PERMISSION_DENIED",
            "message": format!("{echoed}. Vertex AI is disabled in project {PROJECT_NUMBER}."),
            "details": [
                {
                    "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                    "reason": "SERVICE_DISABLED",
                    "domain": "googleapis.com",
                    "metadata": {
                        "consumer": format!("projects/{PROJECT_NUMBER}"),
                        "containerInfo": PROJECT_NUMBER
                    }
                },
                {
                    "@type": "type.googleapis.com/google.rpc.Help",
                    "links": [{"description": "Enable Vertex AI", "url": activation_url}]
                }
            ]
        }
    });
    let capture = capture_recordings(&settings, &echoed, rejection(403, error_body)).await;
    assert_eq!(capture.requests.len(), 5);
    for request in &capture.requests {
        assert_eq!(
            request.url,
            format!(
                "https://europe-west4-aiplatform.googleapis.com/v1/projects/{PROJECT}/locations/europe-west4/publishers/google/models/gemini-3.5-flash-lite:streamGenerateContent?alt=sse"
            )
        );
        assert_eq!(request.headers["Authorization"], format!("Bearer {KEY}"));
    }
    let runner = ScenarioRunner::new(Arc::new(ProviderModelFactory));
    for (provider, scenario, recording) in &capture.writes {
        assert_eq!(recording.base_url.as_deref(), Some(FIXTURE_URL));
        let json = serde_json::to_string(recording).expect("JSON");
        assert!(!json.contains(PROJECT));
        assert!(!json.contains(PROJECT_NUMBER));
        assert!(!json.contains(KEY));
        let outcome = runner
            .replay(*provider, *scenario, recording)
            .await
            .expect("replay sanitized Vertex recording");
        assert_eq!(outcome.remaining_exchanges, 0);
    }
    let RecordedResponse::Json {
        body,
        headers,
        status,
    } = &capture.writes[0].2.exchanges[0].response
    else {
        panic!("recorded Vertex error response");
    };
    assert_eq!(*status, 403);
    assert_eq!(
        body["error"]["message"],
        "[redacted] [redacted] projects/vertex-test. Vertex AI is disabled in project [redacted]."
    );
    assert_eq!(
        body["error"]["details"][0]["metadata"]["consumer"],
        "projects/vertex-test"
    );
    assert_eq!(
        body["error"]["details"][0]["metadata"]["containerInfo"],
        "[redacted]"
    );
    assert_eq!(
        body["error"]["details"][1]["links"][0]["url"],
        format!("{activation_page}?project=[redacted]")
    );
    assert_eq!(
        headers.as_raw()["x-recorded-echo"],
        "[redacted] [redacted] projects/vertex-test"
    );
    let Some(RecordedBody::Json(body)) = &capture.writes[1].2.exchanges[1].request.body else {
        panic!("recorded Vertex continuation body");
    };
    assert_eq!(
        body["contents"][1]["parts"][0]["functionCall"]["args"]["echo"],
        "[redacted] [redacted] projects/vertex-test"
    );
}

#[tokio::test]
async fn records_vertex_stream_errors_without_project_numbers() {
    let body = json!({
        "error": {
            "code": 403,
            "message": format!("Access denied for projects/{PROJECT_NUMBER}"),
            "details": [{
                "metadata": {
                    "consumer": format!("projects/{PROJECT_NUMBER}"),
                    "containerInfo": PROJECT_NUMBER,
                }
            }]
        }
    });
    let first = RecordedResponse::Sse {
        status: 200,
        headers: Default::default(),
        events: vec![RecordedEvent {
            event: None,
            data: body.to_string(),
        }],
        end: StreamEnd::Done,
    };
    let echoed = "in project 7";
    let capture = capture_recordings(&vertex_settings(PROJECT), echoed, first).await;
    let Some(RecordedBody::Json(continuation)) = &capture.writes[1].2.exchanges[1].request.body
    else {
        panic!("recorded Vertex continuation body");
    };
    assert_eq!(
        continuation["contents"][1]["parts"][0]["functionCall"]["args"]["echo"],
        echoed
    );
    let (_, _, recording) = &capture.writes[0];
    assert!(
        !serde_json::to_string(recording)
            .unwrap()
            .contains(PROJECT_NUMBER)
    );
    let outcome = ScenarioRunner::new(Arc::new(ProviderModelFactory))
        .replay(Provider::Vertex, Scenario::TextTurn, recording)
        .await
        .expect("replay stream error");
    let [StepOutcome::Error { error, .. }] = outcome.steps.as_slice() else {
        panic!("expected one blocked step");
    };
    assert_eq!(error.core.kind, ErrorKind::RejectedKey);
    assert_eq!(
        error.core.message,
        "HTTP 403: Access denied for projects/vertex-test"
    );
}

#[tokio::test]
async fn vertex_project_names_can_match_wire_fields_and_tool_names() {
    let runner = ScenarioRunner::new(Arc::new(ProviderModelFactory));
    for project in ["provider", "contents", "content", "lookup"] {
        let settings = vertex_settings(project);
        let capture = capture_recordings(&settings, "Done", rejection(307, json!(""))).await;
        for (provider, scenario, recording) in &capture.writes {
            runner
                .replay(*provider, *scenario, recording)
                .await
                .unwrap_or_else(|error| panic!("{project}, {scenario:?}: {error}"));
        }
    }
}

fn vertex_settings(project: &str) -> RecordingSettings {
    RecordingSettings::read(Provider::Vertex, &|name| {
        Some(
            match name {
                "RECORD_VERTEX_PROJECT" => project,
                "RECORD_VERTEX_LOCATION" => "europe-west4",
                "RECORD_VERTEX_ACCESS_TOKEN" => KEY,
                _ => panic!("unexpected settings lookup for {name}"),
            }
            .to_owned(),
        )
    })
    .expect("Vertex settings")
}
