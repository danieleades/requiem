# Requiem

[![codecov](https://codecov.io/gh/danieleades/requiem/graph/badge.svg?token=xZLcLKU4D8)](https://codecov.io/gh/danieleades/requiem)
[![Continuous integration](https://github.com/danieleades/requiem/actions/workflows/CI.yml/badge.svg)](https://github.com/danieleades/requiem/actions/workflows/CI.yml)

Requiem is a plain-text requirements management tool. It is a spiritual successor to [Doorstop](https://github.com/doorstop-dev/doorstop), but aims to:

- be much, much faster
- support multiple parents per requirement
- integrate with existing plain-text documentation tools such as [Sphinx](https://github.com/sphinx-doc/sphinx) and [MdBook](https://github.com/rust-lang/mdBook)

This project is in its early stages and not ready for production use yet. Contributions are very welcome.

It is also an experiment in using structured specifications to drive development with AI agents. The [MCP server](req-mcp/README.md) gives agents access to a project's requirements.

The package is named `requirements-manager`, the project is Requiem (a contraction), and the command is `req`.

## Features

- Requirements are markdown files with YAML frontmatter, UUIDs, tags and any number of parents
- Links are flagged for review when a parent changes (`req review`)
- Listing, filtering and relationship views, with JSON and CSV output (`req list`, `req show`)
- Checks for cycles, broken links, invalid files and misplaced files (`req validate`)
- Renaming that keeps links intact (`req rename`), and repair of out-of-date HRIDs and paths (`req sync`)
- Templates for new requirements
- Generated MdBook navigation (`req export summary`)

## Installation

```sh
cargo install requirements-manager
```

The commands below may be newer than the latest release. To install the development version:

```sh
cargo install --git https://github.com/danieleades/requiem requirements-manager
```

## Quick start

```sh
req init
req create USR --title "User Login" --body "Users shall be able to log in"
req create SYS --parent USR-001 --title "Authentication Service"
req list --view tree
req validate
```

See the [documentation](https://danieleades.github.io/requiem/) for a guide, or `req --help` for all commands.

A requirement looks like this:

```markdown
---
_version: '1'
uuid: 81e63bac-4035-47b5-b273-ac13e47a2ff6
created: 2025-07-22T13:14:40.510075462Z
tags:
- auth
parents:
- uuid: 4bfeb7d5-d168-44a7-b0f1-e292c1c89b9a
  fingerprint: e533784ff58c16cbf08e436cb06f09e0
  hrid: USR-001
---
# SYS-001 Authentication Service

The system shall provide an authentication service.
```

## Development

- `req-core`: domain and storage library (package `requirements-manager-core`)
- `req`: the `req` command-line tool (package `requirements-manager`)
- `req-mcp`: Model Context Protocol server (package `requirements-manager-mcp`)
- `docs/`: the MdBook guide, which includes this project's own requirements in `docs/src/requirements/`

Requiem manages its own requirements:

```sh
cargo run --bin req -- -r docs/src/requirements status
```

---

*Was this useful? [Buy me a coffee](https://github.com/sponsors/danieleades/sponsorships?sponsor=danieleades&preview=true&frequency=recurring&amount=5)*
