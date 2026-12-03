# 5. Releases, deployment, and why there is no telemetry

Status: accepted, 2026-12-01

## Decision

- **Releases.** semantic-release runs after CI passes on `main`. Breaking changes bump the
  minor version so versions stay below 1.0.0; a `v0.0.0` root tag is created on the first run
  because semantic-release otherwise starts at 1.0.0. One version is written to the Cargo
  workspace, the Python package and the Node package. npm publishing is configured with
  `npmPublish: false`; PyPI and crates.io are not configured yet.
- **Demo.** `demo/demo.tape` (VHS) renders the README GIF and still; `demo/walkthrough.tape`
  renders the 1 to 3 minute walkthrough with on-screen captions. The release job regenerates
  both before the release commit.
- **Deploy.** A library gets a static site: `scripts/build_site.py` writes the demo, the
  walkthrough, usage, the latest numbers and the browser playground (ADR 6) to `site/dist`,
  and wrangler deploys it as a
  Workers static-assets project after each release. The job is skipped with a notice when
  `CLOUDFLARE_API_TOKEN` or `CLOUDFLARE_ACCOUNT_ID` is missing, and smoke-tests the live URL
  otherwise; a failure is written to the release notes and fails the job.
- **Telemetry.** Telemetry is for services and agent runs. Tailor makes no network
  calls, no LLM calls and has no service, so it emits no spans, metrics or logs and ships no
  Grafana dashboard or `obs` compose profile. The one place a model is involved, the
  summariser, is the caller's code and is traced by the caller's SDK. If an adapter ever makes
  calls, it will use the OpenTelemetry GenAI conventions pinned at
  `open-telemetry/semantic-conventions-genai` v0.1.0.
