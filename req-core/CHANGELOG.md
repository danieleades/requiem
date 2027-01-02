# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/danieleades/requiem/compare/requirements-manager-core-v0.2.0...requirements-manager-core-v0.3.0) - 2027-01-02

### Fixed

- list misplaced files in a fixed order ([#272](https://github.com/danieleades/requiem/pull/272))
- [**breaking**] save parent HRIDs with the configured digits ([#268](https://github.com/danieleades/requiem/pull/268))
- show the current HRID of renamed parents ([#257](https://github.com/danieleades/requiem/pull/257))
- [**breaking**] reject invalid digits in the config file ([#263](https://github.com/danieleades/requiem/pull/263))
- let req config set work without init and change digits ([#251](https://github.com/danieleades/requiem/pull/251))
- show the current parent in req review ([#250](https://github.com/danieleades/requiem/pull/250))

### Other

- [**breaking**] parse requirement files without copying each line ([#273](https://github.com/danieleades/requiem/pull/273))
- count requirements without copying their links ([#275](https://github.com/danieleades/requiem/pull/275))
- compute each parent's fingerprint once ([#274](https://github.com/danieleades/requiem/pull/274))
- return exit codes instead of exiting ([#266](https://github.com/danieleades/requiem/pull/266))
- [**breaking**] plan deletions in the core ([#267](https://github.com/danieleades/requiem/pull/267))
- [**breaking**] store and lend requirement content as one value ([#265](https://github.com/danieleades/requiem/pull/265))
- [**breaking**] move file handling out of the domain ([#262](https://github.com/danieleades/requiem/pull/262))

## [0.2.0](https://github.com/danieleades/requiem/compare/requirements-manager-core-v0.1.1...requirements-manager-core-v0.2.0) - 2026-12-27

### Other

- [**breaking**] replace unmaintained dependencies ([#248](https://github.com/danieleades/requiem/pull/248))
