# CLI Command Reference

Current command set for the `req` CLI. The default command is `status`.

## Quick Map

- `status` — counts by kind + suspect/path drift summary (default)
- `create` — create a requirement (namespaces via dash-separated KIND)
- `link` / `unlink` — manage parent-child links
- `review` — list suspect links; `--accept` to update fingerprints
- `sync` — update stored parent HRIDs and/or move files to canonical paths
- `list` — filtered listings with relationship views (`parents`, `children`, `tree`, etc.)
- `show` — pretty detail view of a single requirement
- `validate` — health checks (file structure, paths, links, suspect links)
- `graph` — print the graph in Graphviz DOT format
- `complete` — generate a shell completion script
- `export summary` — update the requirements list in an MdBook `SUMMARY.md`
- `init`, `kind`, `rename`, `move`, `delete`, `config`

## Global Synopsis

```
req [OPTIONS] <COMMAND>
```

Running `req` with no subcommand executes `req status`.

### Getting Help

```bash
req --help
req create --help
req review --help
req sync --help
```

### Global Options

- `-v, --verbose` — increase logging (repeatable, up to TRACE)
- `-r, --root <PATH>` — requirements directory (default: `.`)

Examples:

```bash
req -v status                  # INFO logging
req --root ./docs/src/requirements create USR --title "Example"
```

## Commands

### status

```
req status [--output table|json] [--quiet]
```

Shows counts by kind plus suspect-link and path-drift totals. Exits with code `2` when suspect links or path issues exist (CI-friendly).

### create

```
req create <KIND> [--parent <PARENT>...] [--title <TITLE>] [--body <BODY>]
```

Creates a requirement with the next ID for the KIND. `req add` is an alias. KIND supports namespaces via dash-separated tokens (e.g., `AUTH-USR`). Templates in `.req/templates/` are used when no title/body is supplied. HRID is stored in the first heading, not in frontmatter.

### link / unlink

```
req link <CHILD> <PARENT>
req unlink <CHILD> <PARENT>
```

Creates or removes parent-child relationships. Multiple parents per child are supported. `link` refuses to create a cycle. `unlink` also works when the requirements already contain a cycle, which other commands that load requirements refuse, except for `validate` (see [Cycles](../working-with-requirements/linking.md#cycles)).

### review

```
req review [--child <HRID>] [--parent <HRID>] [--kind <KIND>] [--quiet]
req review --accept --child <HRID> --parent <HRID> [--dry-run] [--yes]
req review --accept --all [--child <HRID>] [--parent <HRID>] [--kind <KIND>] [--dry-run] [--yes]
```

Lists suspect links (fingerprint drift or missing parents). `--detail` adds paths and fingerprints, and `--format json` or `ndjson` gives machine-readable output. Exits `2` when suspects exist. Use `--accept` to update fingerprints after review, either for one link (`--child` and `--parent`) or for every suspect link matching the filters (`--all`). Add `--dry-run` to list the links without changing them. `req suspect` is a deprecated alias.

Exit codes with `--accept`:

- `0`: the links were accepted, or there was nothing to accept
- `1`: the requirements could not be read or saved
- `2`: matching links remain suspect, because their parent requirement is missing or `--dry-run` was given
- `64`: no link exists between the given child and parent, or neither `--all` nor both of `--child` and `--parent` were given
- `130`: cancelled at the prompt

### sync

```
req sync [--what parents|paths|all] [--check] [--dry-run] [--yes] [--quiet]
```

`parents` updates stored parent HRIDs in children. `paths` moves files to canonical locations (respecting namespace/path mode). `all` does both. Moving files needs confirmation, even with `--quiet`; `--yes` skips it. Nothing is changed if a move would overwrite another file. `--check`/`--dry-run` are non-destructive, and `--check` exits with `2` when drift is found.

### validate

```
req validate [--check <TYPE>...] [--fix] [--dry-run] [--output table|json|summary] [--quiet] [--yes]
```

Reports every problem found, with how to resolve it. By default all checks run; `--check` limits them:

- `structure` — requirement files that cannot be parsed, duplicate UUIDs, duplicate HRIDs, and kinds that are not allowed
- `paths` — files that are not at their canonical paths
- `links` — circular dependencies, parents that do not exist, and stale parent HRIDs
- `suspect` — parents that changed since the link was last reviewed

Files that cannot be parsed are listed as they are found, and other problems once every requirement is loaded. With `--output json` everything is printed together at the end.

Markdown files without a `_version` in their frontmatter are [not requirements](../configuration/directory-structure.md#other-markdown-files), so they are not checked.

A link to a requirement whose own file has a structural problem is not reported as broken. Resolve structural problems first, then validate again.

`--fix` moves files to their canonical paths and updates stale parent HRIDs. It never changes anything while there are structural problems, or when a move would overwrite another file. `--dry-run` shows what `--fix` would do.

Exit codes: `0` when there are no issues, `2` when issues remain, and `1` when the repository cannot be loaded at all (e.g. invalid configuration).

### list

```
req list [HRID...] [--kind <KIND>...] [--namespace <NS>...] [--tag <TAG>...]
        [--contains <TEXT>|--regex <RE>] [--view <VIEW>] [--output table|json|csv]
```

Filters by kind/namespace/tags/text. Relationship views include `parents`, `children`, `ancestors`, `descendants`, `tree`, and `context`. Default limit is 200 rows.

### show

```
req show <HRID> [--with-content] [--edit] [--output pretty|json|markdown|raw]
```

Displays a requirement's metadata, parents and children. `--with-content` adds the body, `--output raw` prints the file, and `--edit` opens it in `$EDITOR`.

### init

```
req init [--kinds <KIND>...]
```

Creates `.req/config.toml` and `.req/templates/`. `--kinds` adds an empty template for each kind, but does not register them; use [`req kind add`](#kind) for that.

### kind

```
req kind add <KIND>... [--description <TEXT>]
req kind remove <KIND>...
req kind list
```

Registers allowed kinds and optional descriptions in `.req/config.toml`. If no kinds are registered, all are allowed. A change that would disallow a kind in use is refused.

### rename / move / delete

- `req rename <HRID> <NEW_HRID>` — change the HRID, move the file to its canonical path, and update the parent HRID in its children
- `req move <HRID> <PATH>` — move file to a new path, relative to the root; if the path changes the HRID, also update the parent HRID in its children. The path must be a `.md` file inside the root, outside `.req`, and give an HRID of an allowed kind
- `req delete <HRID> [--cascade|--orphan] [--dry-run] [--yes]` — delete with safety flags

### config

```
req config show
req config get <KEY>
req config set subfolders_are_namespaces <true|false>
req config set digits <1-9>
```

Shows or changes `.req/config.toml`. After a change, `req sync --what paths` moves files that are now misplaced. Use `req kind` for kinds.

### export summary

```
req export summary [--file <PATH>] [--check] [--quiet]
```

Updates the list of requirements in an MdBook `SUMMARY.md`. `--check` changes nothing and exits `2` if the list is out of date. See [Using with MdBook](../integration/mdbook.md#generated-navigation).

### graph

```
req graph [HRID...] [--ancestors | --descendants]
```

Prints the requirements graph in Graphviz DOT format, with arrows from parents to children. With HRIDs, it includes only those requirements, their ancestors and their descendants. Add `--ancestors` or `--descendants` to include only one of the two. To draw it, install [Graphviz](https://graphviz.org) and run `req graph | dot -Tsvg -o graph.svg`.

### complete

```
req complete <bash|elvish|fish|powershell|zsh>
```

Prints a completion script for the shell. See [Shell Completions](../getting-started/installation.md#shell-completions) for how to install it.
