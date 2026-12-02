//! Explicit credential selection for Vertex AI recordings.

use ai_testkit::provider::Provider;

use crate::error::Error;

use super::RecordingSettings;

#[test]
fn vertex_requires_each_explicit_setting_even_when_an_api_key_exists() {
    let settings = [
        ("RECORD_VERTEX_PROJECT", "secret-test-project"),
        ("RECORD_VERTEX_LOCATION", "global"),
        ("RECORD_VERTEX_ACCESS_TOKEN", "test-access-token"),
        ("RECORD_API_KEY", "unrelated-api-key"),
    ];
    for (missing, _) in &settings[..3] {
        let result = RecordingSettings::read(Provider::Vertex, &|name| {
            settings.iter().find_map(|(key, value)| {
                (*key == name).then_some(if key == missing { " \t" } else { value }.to_owned())
            })
        });
        assert!(
            matches!(result, Err(Error::MissingRecordSetting { name }) if name == *missing),
            "expected a missing {missing} error"
        );
    }
}
