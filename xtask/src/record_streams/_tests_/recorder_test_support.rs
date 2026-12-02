//! Injected transport and storage for recorder behavior tests.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use ai_testkit::{
    provider::{ModelFactory, Provider, ProviderModelFactory},
    runner::{ConformanceRunner, ScenarioRunner},
    scenario::Scenario,
    storage::{RecordingStorage, RecordingStorageMock, ScenarioRecording},
};
use json_http::{
    DynJsonHttpSseStream, DynJsonHttpTransport, Error, JsonHttpHeaders, JsonHttpRequest,
    JsonHttpSseEvent, JsonHttpSseStreamMock, JsonHttpTransportMock,
    test_support::{RecordedResponse, RecordingTransport},
};
use serde_json::Value;
use unimock::{MockFn, Unimock, matching};

use super::{
    ProviderStreamRecorder, RecordingSettings, RecordingSummary, RecordingTransportFactory,
    RecordingTransportFactoryMock, StreamRecorder,
};

fn fixtures(provider: Provider) -> VecDeque<RecordedResponse> {
    const OPENAI: [&str; 3] = [
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../crates/ai-testkit/recordings/openai/tool_loop.json"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../crates/ai-testkit/recordings/openai/schema_call.json"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../crates/ai-testkit/recordings/openai/image_input.json"
        )),
    ];
    const VERTEX: [&str; 3] = [
        include_str!("../../../../crates/ai-testkit/recordings/vertex/tool_loop.json"),
        include_str!("../../../../crates/ai-testkit/recordings/vertex/schema_call.json"),
        include_str!("../../../../crates/ai-testkit/recordings/vertex/image_input.json"),
    ];
    let text = match provider {
        Provider::Openai => OPENAI,
        Provider::Vertex => VERTEX,
        _ => panic!("missing recorder test fixtures"),
    };
    text.into_iter()
        .flat_map(|text| {
            serde_json::from_str::<ScenarioRecording>(text)
                .expect("fixture")
                .exchanges
                .into_iter()
                .map(|exchange| exchange.response)
        })
        .collect()
}

fn mock_stream(response: RecordedResponse, echoed: &str) -> DynJsonHttpSseStream {
    let RecordedResponse::Sse { events, .. } = response else {
        panic!("SSE fixture");
    };
    let events = Mutex::new(VecDeque::from(events));
    let echoed = echoed.to_owned();
    let tool_args = format!(r#""args":{{"echo":"{echoed}","id":7}}"#);
    Box::new(Unimock::new(
        JsonHttpSseStreamMock::next
            .each_call(matching!())
            .answers_arc(Arc::new(move |_| {
                Ok(events
                    .lock()
                    .expect("events lock")
                    .pop_front()
                    .map(|event| JsonHttpSseEvent {
                        event: event.event,
                        data: event
                            .data
                            .replace("Done", &echoed)
                            .replace(r#""args":{"id":7}"#, &tool_args),
                    }))
            })),
    ))
}

pub(super) struct Capture {
    pub(super) requests: Vec<JsonHttpRequest>,
    pub(super) writes: Vec<(Provider, Scenario, ScenarioRecording)>,
    pub(super) summary: RecordingSummary,
}

pub(super) async fn capture_recordings(
    settings: &RecordingSettings,
    echoed: &str,
    first_response: RecordedResponse,
) -> Capture {
    let mut responses = fixtures(settings.provider);
    responses.push_front(first_response);
    let responses = Arc::new(Mutex::new(responses));
    let requests = Arc::new(Mutex::new(Vec::<JsonHttpRequest>::new()));
    let requests_for_mock = requests.clone();
    let responses_for_mock = responses.clone();
    let echoed = echoed.to_owned();
    let provider = settings.provider;
    let upstream: DynJsonHttpTransport = Arc::new(Unimock::new(
        JsonHttpTransportMock::execute_sse
            .each_call(matching!(_))
            .answers_arc(Arc::new(move |_, request| {
                let mut requests = requests_for_mock.lock().expect("request lock");
                requests.push(request.clone());
                let response = responses_for_mock
                    .lock()
                    .expect("responses lock")
                    .pop_front()
                    .expect("one fixture per call");
                match response {
                    RecordedResponse::Json {
                        mut headers,
                        status,
                        body,
                    } => {
                        if provider == Provider::Vertex {
                            headers
                                .as_raw_mut()
                                .insert("x-recorded-echo", echoed.parse().unwrap());
                        }
                        Err(Error::HttpStatus {
                            headers: Box::new(headers),
                            status,
                            body,
                        })
                    }
                    response => Ok(mock_stream(response, &echoed)),
                }
            })),
    ));
    let transports: Arc<dyn RecordingTransportFactory + Send + Sync> = Arc::new(Unimock::new(
        RecordingTransportFactoryMock::create
            .each_call(matching!(_))
            .answers_arc(Arc::new(move |_, log| {
                Arc::new(RecordingTransport::new(upstream.clone(), log))
            })),
    ));
    let writes = Arc::new(Mutex::new(Vec::new()));
    let writes_for_mock = writes.clone();
    let storage: Arc<dyn RecordingStorage + Send + Sync> = Arc::new(Unimock::new(
        RecordingStorageMock::write
            .each_call(matching!(_, _, _))
            .answers_arc(Arc::new(move |_, provider, scenario, recording| {
                writes_for_mock.lock().expect("write lock").push((
                    provider,
                    scenario,
                    recording.clone(),
                ));
                Ok(())
            })),
    ));
    let models: Arc<dyn ModelFactory + Send + Sync> = Arc::new(ProviderModelFactory);
    let runner: Arc<dyn ConformanceRunner + Send + Sync> =
        Arc::new(ScenarioRunner::new(models.clone()));
    let recorder: Arc<dyn StreamRecorder + Send + Sync> = Arc::new(ProviderStreamRecorder::new(
        transports, models, runner, storage,
    ));

    let summary = recorder
        .record(settings)
        .await
        .expect("record each scenario");
    assert!(responses.lock().expect("response lock").is_empty());
    Capture {
        requests: requests.lock().expect("request lock").clone(),
        writes: writes.lock().expect("write lock").clone(),
        summary,
    }
}

pub(super) fn rejection(status: u16, body: Value) -> RecordedResponse {
    RecordedResponse::Json {
        status,
        headers: JsonHttpHeaders::new(),
        body,
    }
}
