# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1](https://github.com/danieleades/requiem/releases/tag/requirements-manager-core-v0.1.1) - 2026-12-24

### Added

- [**breaking**] recognise requirements by their _version field ([#242](https://github.com/danieleades/requiem/pull/242))
- show changes since the latest commit in req status ([#190](https://github.com/danieleades/requiem/pull/190))
- check file structure in validate and reject parent cycles on load ([#191](https://github.com/danieleades/requiem/pull/191))
- improve Sphinx/mdBook integration ([#152](https://github.com/danieleades/requiem/pull/152))
- *(mcp)* add update, link/unlink, and delete requirement tools ([#151](https://github.com/danieleades/requiem/pull/151))
- [**breaking**] use xxHash3 (128-bit) for requirement fingerprints ([#147](https://github.com/danieleades/requiem/pull/147))
- implement lowercase namespace support (CORE-DFT-014) ([#102](https://github.com/danieleades/requiem/pull/102))
- implement 'add' and 'review' MCP endpoints ([#96](https://github.com/danieleades/requiem/pull/96))
- add 'kind' metadata ([#72](https://github.com/danieleades/requiem/pull/72))
- add model context protocol server ([#71](https://github.com/danieleades/requiem/pull/71))

### Fixed

- refuse kind changes that disallow kinds in use
- name unknown requirements by HRID in link errors
- refuse moves to paths that would not be loaded ([#232](https://github.com/danieleades/requiem/pull/232))
- [**breaking**] keep unrecognised frontmatter fields when rewriting files ([#231](https://github.com/danieleades/requiem/pull/231))
- *(deps)* update rust crate toml to v1 ([#209](https://github.com/danieleades/requiem/pull/209))
- never overwrite existing files when creating or moving requirements ([#213](https://github.com/danieleades/requiem/pull/213))
- *(deps)* update rust crate walkdir to v3 ([#210](https://github.com/danieleades/requiem/pull/210))
- harden storage durability and correct CLI/domain defects ([#146](https://github.com/danieleades/requiem/pull/146))
- *(core)* prevent panic on missing parent HRID ([#95](https://github.com/danieleades/requiem/pull/95))

### Other

- [**breaking**] remove unused code from req-core ([#241](https://github.com/danieleades/requiem/pull/241))
- format with the 2024 style edition ([#230](https://github.com/danieleades/requiem/pull/230))
- declare shared dependencies once for the workspace ([#225](https://github.com/danieleades/requiem/pull/225))
- share end-to-end helpers and cover untested commands ([#222](https://github.com/danieleades/requiem/pull/222))
- *(deps)* update rust crate uuid to v1.30.0 ([#207](https://github.com/danieleades/requiem/pull/207))
- [**breaking**] return concrete error types from req-core ([#189](https://github.com/danieleades/requiem/pull/189))
- pin nightly for lints and fix failing checks ([#185](https://github.com/danieleades/requiem/pull/185))
- split god modules into focused submodules ([#148](https://github.com/danieleades/requiem/pull/148))
- *(deps)* bump criterion from 0.7.0 to 0.8.2
- *(deps)* bump borsh from 1.5.7 to 1.6.0 ([#97](https://github.com/danieleades/requiem/pull/97))
- *(cli)* add cycle detection ([#100](https://github.com/danieleades/requiem/pull/100))
