# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/danieleades/requiem/compare/requirements-manager-v0.2.0...requirements-manager-v0.3.0) - 2027-01-02

### Added

- add req graph ([#253](https://github.com/danieleades/requiem/pull/253))

### Fixed

- list misplaced files in a fixed order ([#272](https://github.com/danieleades/requiem/pull/272))
- [**breaking**] save parent HRIDs with the configured digits ([#268](https://github.com/danieleades/requiem/pull/268))
- show the current HRID of renamed parents ([#257](https://github.com/danieleades/requiem/pull/257))
- [**breaking**] reject invalid digits in the config file ([#263](https://github.com/danieleades/requiem/pull/263))
- exit quietly when a pipe is closed ([#255](https://github.com/danieleades/requiem/pull/255))
- keep missing parents distinct in req graph ([#256](https://github.com/danieleades/requiem/pull/256))
- let req config set work without init and change digits ([#251](https://github.com/danieleades/requiem/pull/251))
- list what req delete would delete ([#252](https://github.com/danieleades/requiem/pull/252))
- show the current parent in req review ([#250](https://github.com/danieleades/requiem/pull/250))

### Other

- count requirements without copying their links ([#275](https://github.com/danieleades/requiem/pull/275))
- return exit codes instead of exiting ([#266](https://github.com/danieleades/requiem/pull/266))
- [**breaking**] plan deletions in the core ([#267](https://github.com/danieleades/requiem/pull/267))
- [**breaking**] store and lend requirement content as one value ([#265](https://github.com/danieleades/requiem/pull/265))
- [**breaking**] move file handling out of the domain ([#262](https://github.com/danieleades/requiem/pull/262))

## [0.2.0](https://github.com/danieleades/requiem/compare/requirements-manager-v0.1.1...requirements-manager-v0.2.0) - 2026-12-27

### Added

- [**breaking**] recognise requirements by their _version field ([#242](https://github.com/danieleades/requiem/pull/242))
- show the depth limit in the `req list` header ([#235](https://github.com/danieleades/requiem/pull/235))
- complete HRIDs behind an unstable feature ([#227](https://github.com/danieleades/requiem/pull/227))
- generate shell completions ([#105](https://github.com/danieleades/requiem/pull/105))
- add --dry-run to req review --accept ([#226](https://github.com/danieleades/requiem/pull/226))
- show changes since the latest commit in req status ([#190](https://github.com/danieleades/requiem/pull/190))
- check file structure in validate and reject parent cycles on load ([#191](https://github.com/danieleades/requiem/pull/191))
- improve Sphinx/mdBook integration ([#152](https://github.com/danieleades/requiem/pull/152))
- implement lowercase namespace support (CORE-DFT-014) ([#102](https://github.com/danieleades/requiem/pull/102))
- add 'kind' metadata ([#72](https://github.com/danieleades/requiem/pull/72))
- add model context protocol server ([#71](https://github.com/danieleades/requiem/pull/71))

### Fixed

- print only data in machine-readable output ([#247](https://github.com/danieleades/requiem/pull/247))
- make sync and validate --fix safe ([#245](https://github.com/danieleades/requiem/pull/245))
- list requirements in order, without omissions or hangs ([#246](https://github.com/danieleades/requiem/pull/246))
- refuse kind changes that disallow kinds in use
- refuse invalid kinds in init, kind add and the MCP server
- keep the namespace's case in req create
- accept allow_unrecognised in config set
- name unknown requirements by HRID in link errors
- refuse moves to paths that would not be loaded ([#232](https://github.com/danieleades/requiem/pull/232))
- [**breaking**] keep unrecognised frontmatter fields when rewriting files ([#231](https://github.com/danieleades/requiem/pull/231))
- make delete --cascade work on requirements with children ([#220](https://github.com/danieleades/requiem/pull/220))
- *(deps)* update rust crate toml to v1 ([#209](https://github.com/danieleades/requiem/pull/209))
- never overwrite existing files when creating or moving requirements ([#213](https://github.com/danieleades/requiem/pull/213))
- accept only the suspect links matching the filters ([#188](https://github.com/danieleades/requiem/pull/188))
- harden storage durability and correct CLI/domain defects ([#146](https://github.com/danieleades/requiem/pull/146))
- diagnose paths exits with error on mismatches ([#108](https://github.com/danieleades/requiem/pull/108))
- correct misleading cli docs in 'review' command ([#106](https://github.com/danieleades/requiem/pull/106))
- address CLI defects ([#101](https://github.com/danieleades/requiem/pull/101))

### Other

- [**breaking**] replace unmaintained dependencies ([#248](https://github.com/danieleades/requiem/pull/248))
- name the crates consistently and make them publishable ([#244](https://github.com/danieleades/requiem/pull/244))
- delete outdated pages and correct the rest ([#237](https://github.com/danieleades/requiem/pull/237))
- specify that move and rename always update children ([#233](https://github.com/danieleades/requiem/pull/233))
- [**breaking**] remove req diagnose ([#240](https://github.com/danieleades/requiem/pull/240))
- [**breaking**] remove the change column from req status ([#239](https://github.com/danieleades/requiem/pull/239))
- format with the 2024 style edition ([#230](https://github.com/danieleades/requiem/pull/230))
- declare shared dependencies once for the workspace ([#225](https://github.com/danieleades/requiem/pull/225))
- *(list)* simplify the pipeline and test its output ([#219](https://github.com/danieleades/requiem/pull/219))
- share end-to-end helpers and cover untested commands ([#222](https://github.com/danieleades/requiem/pull/222))
- *(deps)* update rust crate uuid to v1.30.0 ([#207](https://github.com/danieleades/requiem/pull/207))
- pin nightly for lints and fix failing checks ([#185](https://github.com/danieleades/requiem/pull/185))
- split god modules into focused submodules ([#148](https://github.com/danieleades/requiem/pull/148))
- *(deps)* bump criterion from 0.7.0 to 0.8.2
- *(deps)* bump borsh from 1.5.7 to 1.6.0 ([#97](https://github.com/danieleades/requiem/pull/97))
- *(cli)* add cycle detection ([#100](https://github.com/danieleades/requiem/pull/100))

## [0.1.1](https://github.com/danieleades/requiem/compare/v0.1.0...v0.1.1) - 2025-11-14

### Added

- embed HRIDs directly in document title instead of frontmatter ([#59](https://github.com/danieleades/requiem/pull/59))
- specify and improve CLI ergonomics ([#48](https://github.com/danieleades/requiem/pull/48))
- add 'list' command ([#45](https://github.com/danieleades/requiem/pull/45))
- allow users to specify directory layout ([#42](https://github.com/danieleades/requiem/pull/42))
- improve error handling ([#25](https://github.com/danieleades/requiem/pull/25))
- support namespaces in HRIDs ([#21](https://github.com/danieleades/requiem/pull/21))

### Other

- *(deps)* bump clap from 4.5.50 to 4.5.51 in the patch-updates group ([#52](https://github.com/danieleades/requiem/pull/52))
- *(deps)* bump petgraph from 0.6.5 to 0.8.3 ([#56](https://github.com/danieleades/requiem/pull/56))
- *(deps)* bump indicatif from 0.17.11 to 0.18.3 ([#58](https://github.com/danieleades/requiem/pull/58))
- *(deps)* bump dialoguer from 0.11.0 to 0.12.0 ([#53](https://github.com/danieleades/requiem/pull/53))
- code quality improvements ([#55](https://github.com/danieleades/requiem/pull/55))
- *(deps)* bump actions/checkout from 4 to 5 ([#29](https://github.com/danieleades/requiem/pull/29))
- *(deps)* bump amannn/action-semantic-pull-request from 5 to 6 ([#30](https://github.com/danieleades/requiem/pull/30))
- *(deps)* bump actions/upload-pages-artifact from 3 to 4 ([#47](https://github.com/danieleades/requiem/pull/47))
- *(deps)* bump astral-sh/setup-uv from 6 to 7 ([#39](https://github.com/danieleades/requiem/pull/39))
- update docs CI job
- Add a project 'book' ([#40](https://github.com/danieleades/requiem/pull/40))
- *(deps)* bump criterion from 0.6.0 to 0.7.0 ([#22](https://github.com/danieleades/requiem/pull/22))
- add sphinx and mdbook examples ([#23](https://github.com/danieleades/requiem/pull/23))
- extend and improve benchmarks ([#20](https://github.com/danieleades/requiem/pull/20))
- release v0.1.0 ([#11](https://github.com/danieleades/requiem/pull/11))
