//! Credentialed end-to-end checks for every image-capable catalog model.

mod catalog_tests;
mod layout_tests;
#[path = "../support/live_vertex.rs"]
mod live_vertex;
mod provider_tests;
mod retry_tests;
mod runner_tests;
mod validation_tests;
mod workflow_tests;
