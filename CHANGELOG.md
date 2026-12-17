# Changelog

## [0.13.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.12.0...v0.13.0) (2026-12-17)

### Features

* **wasm:** accept a JavaScript summariser and token counter in fitJson ([b165534](https://github.com/issamYahiaoui/llm-context-fit/commit/b1655348e34823b58ab054099083a02ceed4550f))

## [0.12.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.11.1...v0.12.0) (2026-12-16)

### Features

* **cli:** forward encoding features to the CLI and both bindings ([4e7d80f](https://github.com/issamYahiaoui/llm-context-fit/commit/4e7d80f7b2b459564afa4c0863befa3a08a0b50a))
* **core:** split exact token counting into o200k and cl100k features ([6ad2e23](https://github.com/issamYahiaoui/llm-context-fit/commit/6ad2e23d7e55e32d3634301d256d63c4f0634f80))

## [0.11.1](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.11.0...v0.11.1) (2026-12-15)

### Performance Improvements

* **core:** stop counting tokens once a fit check passes its limit ([98ee23d](https://github.com/issamYahiaoui/llm-context-fit/commit/98ee23d4564e55bfcf8289e2bce73a79698dceb7))

## [0.11.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.10.0...v0.11.0) (2026-12-14)

### Features

* **node:** add fitAsync for a summariser that returns a promise ([89e09be](https://github.com/issamYahiaoui/llm-context-fit/commit/89e09be1f14523de9b154bc2d3b1aed8a4503090))
* **python:** add fit_async for an async summariser ([55039f6](https://github.com/issamYahiaoui/llm-context-fit/commit/55039f6ca7a7cf792beed3487c9475b269a19d81))

### Performance Improvements

* **bench:** measure fit_async against a fake async summariser ([8fbf39e](https://github.com/issamYahiaoui/llm-context-fit/commit/8fbf39eff53d03bd1533ef52672efe978971a538))

## [0.10.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.9.0...v0.10.0) (2026-12-11)

### Features

* **bindings:** accept text_mode in Python and Node ([b70ee94](https://github.com/issamYahiaoui/llm-context-fit/commit/b70ee94ebc840e6399861c43df6be37e4332ee99))
* **core:** add a head_tail text mode that keeps the start and end of a result ([d2084c8](https://github.com/issamYahiaoui/llm-context-fit/commit/d2084c8e31932a8d425b3a65e4b588490e23cb83))
* **playground:** keep the last line of the build log preset ([fea41dc](https://github.com/issamYahiaoui/llm-context-fit/commit/fea41dcf40d0a9d3080cba2556268e3feca3445b))

## [0.9.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.8.0...v0.9.0) (2026-12-10)

### Features

* **bindings:** accept keep_first_n and keep_last_n in Python and Node ([67efb18](https://github.com/issamYahiaoui/llm-context-fit/commit/67efb186fe37cb521fbdf625551402f022796182))
* **core:** add keep_first_n and keep_last_n policy fields ([b07cd4a](https://github.com/issamYahiaoui/llm-context-fit/commit/b07cd4a6e8c7ac638d6a7c35f8d4862c74e61b95))

## [0.8.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.7.0...v0.8.0) (2026-12-09)

### Features

* **release:** attach prebuilt wheels and Node addons to each release ([8ce30ea](https://github.com/issamYahiaoui/llm-context-fit/commit/8ce30eab6dc63ee08bd6cea007e4499be395cd1a))

### Bug Fixes

* **python:** read the shared vectors as UTF-8 on every platform ([8677bb6](https://github.com/issamYahiaoui/llm-context-fit/commit/8677bb6e2ba618ad1a25d81e12a55551f806b502))
* **release:** keep the lockfile and Node loader on the release version ([3e89777](https://github.com/issamYahiaoui/llm-context-fit/commit/3e89777953b9396d2d073e6299ed08edb1f3aa1f))

## [0.7.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.6.0...v0.7.0) (2026-12-08)

### Features

* **core:** accept and return parsed JSON values ([6ade971](https://github.com/issamYahiaoui/llm-context-fit/commit/6ade9715ed99d6a2e6351254676ab12a45a797d9))

### Performance Improvements

* **python:** pass messages to Rust as Python objects ([6cbd7d5](https://github.com/issamYahiaoui/llm-context-fit/commit/6cbd7d52f92e03b879833a4b3eeceebc33e141b2))

## [0.6.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.5.1...v0.6.0) (2026-12-07)

### Features

* **bindings:** report the cut block and part in Python and Node ([0658eca](https://github.com/issamYahiaoui/llm-context-fit/commit/0658ecaa54229ecfa9b4c8aa6be45893100d6f85))
* cut Anthropic tool_result blocks and group them with tool_use ([5e33c68](https://github.com/issamYahiaoui/llm-context-fit/commit/5e33c6883dd9286c6657cd8e70682e628d8ab19a))

## [0.5.1](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.5.0...v0.5.1) (2026-12-06)

### Bug Fixes

* take the shared stylesheet with the violet accent ([571d26d](https://github.com/issamYahiaoui/llm-context-fit/commit/571d26d3d029e2f445a4f2c8d75f8dc3f93fe486))

## [0.5.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.4.0...v0.5.0) (2026-12-04)

### Features

* **core:** fit with any token counter through fit_json_with_counter ([307eb2d](https://github.com/issamYahiaoui/llm-context-fit/commit/307eb2dc01a7073a8f026e48b7d12edfc4fe1d27))
* **node:** accept a token counter function in fit ([04c0271](https://github.com/issamYahiaoui/llm-context-fit/commit/04c0271b6de78e8d57cc907a9eea160311fbc70a))
* **python:** accept a token counter function in fit ([738796a](https://github.com/issamYahiaoui/llm-context-fit/commit/738796aaf858b940fb8bf41bdd8f31bcb726471e))

## [0.4.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.3.0...v0.4.0) (2026-12-03)

### Features

* **site:** code, JSON and tables in shared blocks, with measured spacing ([98f27c4](https://github.com/issamYahiaoui/llm-context-fit/commit/98f27c427ffee10ef1737a33a33cd8969e7402a4))
* **site:** icon theme switch in the header ([9d8bca3](https://github.com/issamYahiaoui/llm-context-fit/commit/9d8bca3ecd8227cff8b5a46f9b60be7bc1684e7d))

### Bug Fixes

* **site:** align the dropdown arrow and give chips a control border ([5b35cf1](https://github.com/issamYahiaoui/llm-context-fit/commit/5b35cf1add54abe97475dbe7d12e33b7f204d1f3))

## [0.3.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.2.0...v0.3.0) (2026-12-03)

### Features

* **site:** browser playground and a black and white restyle ([4bf3a65](https://github.com/issamYahiaoui/llm-context-fit/commit/4bf3a651ef4688bb2c92ea02b2117c6993684dce))
* **wasm:** build the core for WebAssembly with the bindings' JSON boundary ([0d044ef](https://github.com/issamYahiaoui/llm-context-fit/commit/0d044efb507f4b0ff6ef3bc087fd94a6336ad74e))

## [0.2.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.1.0...v0.2.0) (2026-12-02)

### Features

* truncate_tool_results_evenly shares the cut across tool results by size ([35e2965](https://github.com/issamYahiaoui/llm-context-fit/commit/35e2965536d69bde5c0d416ad3ce7286f3875f4e))

## [0.1.0](https://github.com/issamYahiaoui/llm-context-fit/compare/v0.0.0...v0.1.0) (2026-12-01)

### Features

* **bench:** pure-Python equivalent of the core as the benchmark baseline ([8115a75](https://github.com/issamYahiaoui/llm-context-fit/commit/8115a75998439de9adb76e33d9cf3d1de0fcdfee))
* **bench:** time per fit at 1k messages against the pure-Python baseline ([0a04890](https://github.com/issamYahiaoui/llm-context-fit/commit/0a04890a1689ae79006653c282d3470fe81180d8))
* **cli:** recorded example session and end-to-end CLI tests ([631fd21](https://github.com/issamYahiaoui/llm-context-fit/commit/631fd21fb6822bc6ef8d3a9e9e65620064226ce9))
* **core:** message model, budget policies and structural truncation ([c56bbca](https://github.com/issamYahiaoui/llm-context-fit/commit/c56bbcabf65c0ff866701fb47ba04c870ba9e388))
* **core:** tiktoken-compatible token counter for o200k and cl100k ([ea010f2](https://github.com/issamYahiaoui/llm-context-fit/commit/ea010f2bdf8b28175f86a6c2a5b7d8a117dcf992))
* **node:** napi-rs bindings with Zod validation and typed errors ([7699d3b](https://github.com/issamYahiaoui/llm-context-fit/commit/7699d3bc080647f5d31dcb072fc6b738e25c7381))
* **python:** PyO3 bindings with Pydantic policy and report models ([536352d](https://github.com/issamYahiaoui/llm-context-fit/commit/536352d7fa77f939e70a5632b10de9e88a17cc98))
* **stats:** generated By the numbers table with a CI freshness check ([bc5cbaa](https://github.com/issamYahiaoui/llm-context-fit/commit/bc5cbaa5c83cbfd5d4d9a4312514c3637e7e2807))

### Bug Fixes

* **core:** keep JSON string results valid and large numbers exact ([c6cea72](https://github.com/issamYahiaoui/llm-context-fit/commit/c6cea72fdf037afc6c7ca6d30b5b06707e895457))
* **stats:** count every vitest case and state the binary size tradeoff ([53c3462](https://github.com/issamYahiaoui/llm-context-fit/commit/53c34629674a81e61f47cb84fb7e89a14643b2eb))

### Performance Improvements

* **core:** count each message once and gallop instead of bisect ([64d9717](https://github.com/issamYahiaoui/llm-context-fit/commit/64d9717c1fc78914bd65fa68dcfe7f7e3058e473))
* **core:** count o200k and cl100k with bpe-openai ([d5e9561](https://github.com/issamYahiaoui/llm-context-fit/commit/d5e95617f8e1aff29f9158b9bfdf5e9576c5a165))

Entries are written by semantic-release from the conventional commits on each release.
