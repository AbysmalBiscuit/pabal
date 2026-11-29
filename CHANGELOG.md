# Changelog

## [0.4.1](https://github.com/AbysmalBiscuit/pabal/compare/v0.4.0...v0.4.1) (2026-11-29)


### Features

* **antigravity:** add context on invocations ([a7f213f](https://github.com/AbysmalBiscuit/pabal/commit/a7f213f6de1d0c449355f8be7d0f4b3c8ae7a70c))


### Bug Fixes

* **antigravity:** map the agy 1.5.20 file tools ([a7f213f](https://github.com/AbysmalBiscuit/pabal/commit/a7f213f6de1d0c449355f8be7d0f4b3c8ae7a70c))

## [0.4.0](https://github.com/AbysmalBiscuit/pabal/compare/v0.3.0...v0.4.0) (2026-11-29)


### ⚠ BREAKING CHANGES

* add Codex model-request events and more hook answers ([#29](https://github.com/AbysmalBiscuit/pabal/issues/29))
* add Claude Code's PreSkillShellCommand ([#28](https://github.com/AbysmalBiscuit/pabal/issues/28))
* add Antigravity's SessionStart and answers ([#26](https://github.com/AbysmalBiscuit/pabal/issues/26))

### Features

* add Antigravity's SessionStart and answers ([#26](https://github.com/AbysmalBiscuit/pabal/issues/26)) ([6358ee6](https://github.com/AbysmalBiscuit/pabal/commit/6358ee6bd207bf340ec45a436d5c08eb1921a27b))
* add Claude Code's PreSkillShellCommand ([#28](https://github.com/AbysmalBiscuit/pabal/issues/28)) ([cd6fe79](https://github.com/AbysmalBiscuit/pabal/commit/cd6fe79e8f31cfe6e1f52708b436392cb9aadc53))
* add Codex model-request events and more hook answers ([#29](https://github.com/AbysmalBiscuit/pabal/issues/29)) ([de4fe82](https://github.com/AbysmalBiscuit/pabal/commit/de4fe821b29c4d69fdaf6dfac6aec82b22e99e83))

## [0.3.0](https://github.com/AbysmalBiscuit/pabal/compare/v0.2.2...v0.3.0) (2026-10-12)


### ⚠ BREAKING CHANGES

* `AnySessionStart::add_context` now returns `Option<Response>` (`None` for Grok) instead of `AnySessionStart` implementing `AddContext`. The exhaustive public enums `AnyHarness`, `AnyPayload` and the per-event `Any*` views (`AnySessionStart`, `AnyPreToolUse`, `AnyStop`, ...) gain `Grok` variants, so exhaustive matches on them stop compiling.

### Features

* add the Grok harness ([#21](https://github.com/AbysmalBiscuit/pabal/issues/21)) ([c2d4874](https://github.com/AbysmalBiscuit/pabal/commit/c2d4874d626ef227a1a25a28283d131fcc02df61))

## [0.2.2](https://github.com/AbysmalBiscuit/pabal/compare/v0.2.1...v0.2.2) (2026-10-04)


### Features

* let a Stop hook block the stop ([#18](https://github.com/AbysmalBiscuit/pabal/issues/18)) ([4b7317e](https://github.com/AbysmalBiscuit/pabal/commit/4b7317e143f1e22d5cb0c6162964bb45c5d217b0))

## [0.2.1](https://github.com/AbysmalBiscuit/pabal/compare/v0.2.0...v0.2.1) (2026-10-03)


### Features

* add a PreToolUse input rewrite answer ([#15](https://github.com/AbysmalBiscuit/pabal/issues/15)) ([7543f86](https://github.com/AbysmalBiscuit/pabal/commit/7543f861cc3335c3c300e171ba0c2f54b0491cac))

## [0.2.0](https://github.com/AbysmalBiscuit/pabal/compare/v0.1.0...v0.2.0) (2026-09-27)


### ⚠ BREAKING CHANGES

* add Cursor and Antigravity harnesses ([#9](https://github.com/AbysmalBiscuit/pabal/issues/9))

### Features

* add Cursor and Antigravity harnesses ([#9](https://github.com/AbysmalBiscuit/pabal/issues/9)) ([122dddd](https://github.com/AbysmalBiscuit/pabal/commit/122dddd340c6b7ed2843ccb307e20efd58e1a0d6))

## 0.1.0 (2026-09-27)


### Features

* add pabal v0.1.0 ([#1](https://github.com/AbysmalBiscuit/pabal/issues/1)) ([23566a0](https://github.com/AbysmalBiscuit/pabal/commit/23566a0f47fbe380b5f163a13a6933785790919b))
