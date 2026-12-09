# 5. Releases, deployment, and why there is no telemetry

Status: accepted, 2026-12-01

## Decision

- **Releases.** semantic-release runs after CI passes on `main`. Breaking changes bump the
  minor version so versions stay below 1.0.0; a `v0.0.0` root tag is created on the first run
  because semantic-release otherwise starts at 1.0.0. One version is written to the Cargo
  workspace, the Python package and the Node package. npm publishing is configured with
  `npmPublish: false`; PyPI and crates.io are not configured yet.
- **Prebuilt packages.** The release workflow calls `.github/workflows/packages.yml`, which
  builds on a native runner per platform (Linux x64, macOS arm64, Windows x64): one abi3
  wheel per platform, so a single file covers every CPython from 3.12 on, and one napi
  addon per platform. The Linux wheel is built in a manylinux_2_28 container and the Linux
  addon with napi-rs's glibc 2.17 toolchain, so neither needs a recent distribution. Each
  file is installed on its own platform and runs the shared test vectors before anything is
  attached. The three addons go into one npm tarball with the TypeScript build, because the
  generated loader already looks for each platform's file beside it; that is simpler for users
  than one package per platform while there is no registry. The same workflow runs on every
  pull request, so a platform break is caught before merge rather than at release time.
  Other targets (Linux arm64, musl, macOS x64) are left out until someone asks: each one adds
  a runner and build time to every pull request.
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
