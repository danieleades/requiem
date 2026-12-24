# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1](https://github.com/danieleades/requiem/releases/tag/req-mcp-v0.1.1) - 2026-12-24

### Added

- [**breaking**] recognise requirements by their _version field ([#242](https://github.com/danieleades/requiem/pull/242))
- *(mcp)* add update, link/unlink, and delete requirement tools ([#151](https://github.com/danieleades/requiem/pull/151))
- implement lowercase namespace support (CORE-DFT-014) ([#102](https://github.com/danieleades/requiem/pull/102))
- implement 'add' and 'review' MCP endpoints ([#96](https://github.com/danieleades/requiem/pull/96))
- add 'kind' metadata ([#72](https://github.com/danieleades/requiem/pull/72))
- add model context protocol server ([#71](https://github.com/danieleades/requiem/pull/71))

### Fixed

- refuse kind changes that disallow kinds in use
- refuse invalid kinds in init, kind add and the MCP server
- keep the namespace's case in req create
- *(mcp)* reload requirements from disk on every tool call ([#192](https://github.com/danieleades/requiem/pull/192))
- harden storage durability and correct CLI/domain defects ([#146](https://github.com/danieleades/requiem/pull/146))
- resolve cargo-deny advisories by upgrading rmcp to 2.x ([#128](https://github.com/danieleades/requiem/pull/128))

### Other

- delete outdated pages and correct the rest ([#237](https://github.com/danieleades/requiem/pull/237))
- format with the 2024 style edition ([#230](https://github.com/danieleades/requiem/pull/230))
- declare shared dependencies once for the workspace ([#225](https://github.com/danieleades/requiem/pull/225))
- *(mcp)* split the editing tools by operation ([#216](https://github.com/danieleades/requiem/pull/216))
- *(mcp)* replace deprecated rmcp names ([#217](https://github.com/danieleades/requiem/pull/217))
- *(deps)* update rust crate uuid to v1.30.0 ([#207](https://github.com/danieleades/requiem/pull/207))
- [**breaking**] return concrete error types from req-core ([#189](https://github.com/danieleades/requiem/pull/189))
- pin nightly for lints and fix failing checks ([#185](https://github.com/danieleades/requiem/pull/185))
- *(deps)* bump rmcp from 2.2.0 to 3.0.0 ([#158](https://github.com/danieleades/requiem/pull/158))
- split god modules into focused submodules ([#148](https://github.com/danieleades/requiem/pull/148))
- minor readme improvements ([#103](https://github.com/danieleades/requiem/pull/103))
- *(deps)* bump rmcp from 0.8.5 to 0.9.1 ([#98](https://github.com/danieleades/requiem/pull/98))
- *(cli)* add cycle detection ([#100](https://github.com/danieleades/requiem/pull/100))
- update readme, defects, and tidy up old docs ([#92](https://github.com/danieleades/requiem/pull/92))
