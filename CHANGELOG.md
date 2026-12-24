# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- A markdown file is a requirement if its frontmatter has a `_version`. Other markdown files are always skipped, and an invalid requirement is always an error

### Added

- `req review --accept --dry-run` lists the links that would be accepted, without changing them
- `req complete` generates completion scripts for bash, elvish, fish, PowerShell and zsh
- The unstable `unstable-hrid-completion` Cargo feature adds HRIDs to shell completion
- `req export summary` generates mdBook `SUMMARY.md` navigation from the requirements graph, writing only between `<!-- requiem:summary:start/end -->` markers so hand-written chapters are preserved; `--check` mode fails CI when navigation has drifted ([#90](https://github.com/danieleades/requiem/issues/90))
- `req add` and `req suspect` work as aliases of `req create` and `req review` ([#83](https://github.com/danieleades/requiem/issues/83), [#76](https://github.com/danieleades/requiem/issues/76))
- `req list` shows the depth limit of relationship views in the header ([#75](https://github.com/danieleades/requiem/issues/75))

### Fixed

- `req sync --what all` changes nothing if a file can't be moved, instead of updating only the parent HRIDs
- `req sync` and `req validate --fix` ask before moving files even with `--quiet`. Use `--yes` to skip the prompt
- `req validate --fix --output json` prints only JSON on stdout
- Rewriting a file keeps frontmatter fields that Requiem doesn't recognise, instead of deleting them; a duplicated field is now an error
- An indented `---` inside a multi-line frontmatter value no longer ends the frontmatter
- `req delete --cascade` deletes requirements that have children, instead of failing
- `req sync`, `req move` and `req rename` refuse to overwrite an existing file, instead of silently replacing it ([#211](https://github.com/danieleades/requiem/issues/211))
- `req move` refuses paths that requirements are not loaded from (outside the root, not a `.md` file, or in `.req`) and kinds that are not allowed, instead of losing the requirement or breaking the store
- `req move` accepts an absolute path inside the root when the root is relative
- Directories with names ending in `.md` no longer make every command fail
- `req create` skips IDs whose file already exists but could not be loaded, instead of overwriting the file ([#212](https://github.com/danieleades/requiem/issues/212))
- `req list` prints requirements and links in the same order every time
- `req list --view tree` draws its connecting lines next to the right requirements
- `req review --accept --all` accepts only the links matching `--child`, `--parent` and `--kind`, instead of every suspect link
- `req review --accept` exits `2` when links can't be accepted because their parent is missing, and `64` when the given link doesn't exist or the selection is incomplete ([#76](https://github.com/danieleades/requiem/issues/76))
- `req link` and `req create --parent` name an unknown requirement by its HRID, instead of printing its internal representation
- `req create` keeps the case of the namespace, and uppercases only the kind
- `req kind add` and `req kind remove` refuse to disallow kinds that are in use, instead of leaving a store that no command can load. `req kind remove` no longer asks for confirmation, so its `--yes` option is gone
- `req init --kinds`, `req kind add` and the MCP server refuse empty and otherwise invalid kinds before writing anything

### Fixed

- the MCP server reloads requirements and config from disk on every tool call, so it no longer returns stale data or overwrites edits made since it started ([#91](https://github.com/danieleades/requiem/issues/91))

### Removed

- The `allow_unrecognised` setting, which is no longer needed. It is ignored in existing config files
- The `Δ` column of `req status`, and `delta` in its JSON output, which were always `0`
- `req diagnose paths`: use `req validate --check paths`, which exits `2` instead of `1` when files are misplaced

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
