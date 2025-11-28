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
- `complete` — generate a shell completion script
- `init`, `kind`, `rename`, `move`, `delete`, `config`, `diagnose paths`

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

Shows counts by kind plus suspect-link and path-drift totals. The `Δ` column (`delta` in JSON) is the change in each count since the latest git commit, or `–` (`null` in JSON) if there is no commit to compare with. Exits with code `2` when suspect links or path issues exist (CI-friendly).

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

Creates or removes parent-child relationships. Multiple parents per child are supported. `link` refuses to create a cycle. `unlink` also works when the requirements already contain a cycle, which other commands that load requirements refuse, except for `validate` (see [Cycle Detection](../advanced/cycles.md)).

### review

```
req review [--child <HRID>] [--parent <HRID>] [--kind <KIND>] [--quiet]
req review --accept --child <HRID> --parent <HRID> [--dry-run] [--yes]
req review --accept --all [--child <HRID>] [--parent <HRID>] [--kind <KIND>] [--dry-run] [--yes]
```

Lists suspect links (fingerprint drift or missing parents). Exits `2` when suspects exist. Use `--accept` to update fingerprints after review, either for one link (`--child` and `--parent`) or for every suspect link matching the filters (`--all`). Add `--dry-run` to list the links without changing them. `req suspect` is a deprecated alias.

Exit codes with `--accept`:

- `0`: the links were accepted, or there was nothing to accept
- `2`: matching links remain suspect, because their parent requirement is missing or `--dry-run` was given
- `64`: no link exists between the given child and parent, or neither `--all` nor both of `--child` and `--parent` were given
- `130`: cancelled at the prompt

### sync

```
req sync [--what parents|paths|all] [--check] [--dry-run] [--yes] [--quiet]
```

`parents` updates stored parent HRIDs in children. `paths` moves files to canonical locations (respecting namespace/path mode). `all` does both. `--check`/`--dry-run` are non-destructive; exit `2` when drift is found.

### validate

```
req validate [--check <TYPE>...] [--fix] [--dry-run] [--output table|json|summary] [--quiet] [--yes]
```

Reports every problem found, with how to resolve it. By default all checks run; `--check` limits them:

- `structure` — requirement files that cannot be parsed, duplicate UUIDs, duplicate HRIDs, and kinds that are not allowed
- `paths` — files that are not at their canonical paths
- `links` — circular dependencies, parents that do not exist, and stale parent HRIDs
- `suspect` — parents that changed since the link was last reviewed

With `allow_unrecognised = true`, a markdown file that cannot be parsed is only reported if its frontmatter shows that it is meant to be a requirement. Otherwise every such file is reported.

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
req show <HRID> [--with-children] [--with-parents] [--output table|json]
```

Displays a single requirement with parents/children and metadata. Options vary; use `--help` for full list.

### init

```
req init [--kinds <KIND>...]
```

Creates `.req/config.toml` and `.req/templates/`. Adding kinds here is optional; you can also manage them later via `req kind`.

### kind

```
req kind add <KIND>... [--description <TEXT>]
req kind remove <KIND>...
req kind list
```

Registers allowed kinds and optional descriptions in `.req/config.toml`.

### rename / move / delete

- `req rename <HRID> <NEW_HRID>` — rename HRID and heading
- `req move <HRID> <PATH>` — move file to a new path
- `req delete <HRID> [--cascade|--orphan] [--dry-run] [--yes]` — delete with safety flags

### diagnose

```
req diagnose paths
```

Reports files that are not at their canonical paths (namespaces/path mode aware).

### complete

```
req complete <SHELL>
```

Generates shell completion scripts for the specified shell. Supported shells are `bash`, `zsh`, `fish`, and `powershell`. Output the completion script to stdout and install it to your shell's completion directory.

**Examples:**

```bash
# Generate bash completions
req complete bash > req.bash
sudo install -Dm644 req.bash /usr/share/bash-completion/completions/req

# Generate zsh completions
req complete zsh > _req
mkdir -p ~/.local/share/zsh/site-functions
mv _req ~/.local/share/zsh/site-functions/

# Generate fish completions
req complete fish > req.fish
mkdir -p ~/.config/fish/completions
mv req.fish ~/.config/fish/completions/

# Generate PowerShell completions
req complete powershell >> $PROFILE
```

See the [Shell Completions](../getting-started/installation.md#shell-completions) section in the installation guide for detailed setup instructions.
