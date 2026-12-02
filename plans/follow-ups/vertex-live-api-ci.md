# Enable Vertex live API checks in CI

- **Severity:** Medium. **Effort:** Medium. **Confidence:** High. **Harder later:** No.
- **Kind:** Post-merge task.
- **Added:** 2026-12-02, from branch `calummoore/vertex-support-tad7`.
- **Location:** `.github/workflows/live-models.yml`, `.github/workflows/live-images.yml`, `docs/protocol/live-model-api-tests.md`, `docs/protocol/live-image-api-tests.md`.
- **Reason:** The workflows have no Vertex test project or Cloud identity configured.

- **Terms:** Vertex AI is the Google Cloud API that runs the Gemini models in a Cloud project.
- **Background:** The initial release uses ignored local Vertex probes and keeps the default gate credential-free. This was the rollout decision on 2026-12-02. Each live test reads `LIVE_VERTEX_PROJECT`, `LIVE_VERTEX_LOCATION`, and `LIVE_VERTEX_ACCESS_TOKEN`.
- **Task:** Run the ignored probes against the test project. Add one Vertex job per live workflow with its existing trusted event rules. Run `vertex_catalog` and `vertex_tool_round_trip` in the model job. Run `catalog_tests::vertex_image_catalog` in the image job. Use Google Cloud Workload Identity Federation to mint a short-lived access token for each Vertex job. Give only those jobs OIDC permission and only their test steps the token. Set the project, location, identity provider, and service account through repository Actions variables. Update both live-test protocols, `docs/development.md`, and `xtask/README.md` with the CI coverage and credential setup.
- **Impact if no action:** Vertex API changes can break authentication, tool replay, or image generation without an automated live failure.
- **Needs:** A billing-enabled project with the Vertex AI API and a location that serves both catalog models. The job identity needs `aiplatform.endpoints.predict`. The GitHub jobs need `id-token: write` for their Google Cloud identity exchange.
- **Done when:** Both Vertex live jobs pass for an eligible event. The model job covers the catalog and tool round trip. The image job covers the image catalog. The default gate remains credential-free.
- **Related:** Keep Vertex credentials separate from the shared inputs tracked in [live credential isolation](live-credentials-cross-providers.md).

Run these commands with the Vertex variables set.

```sh
cargo test --locked -p xtask --test live_models vertex -- --ignored --nocapture
cargo test --locked -p xtask --test live_images vertex -- --ignored --nocapture
```
