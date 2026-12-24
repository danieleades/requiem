# Directory Structure

A requirements root is a directory of markdown files, with an optional `.req/` directory for [configuration](./config-file.md) and [templates](../working-with-requirements/templates.md). `req` uses the current directory as the root, or the one given with `--root`.

All `.md` files below the root are loaded, apart from those in `.req/`. A requirement's HRID always comes from its first heading, not its path. The path must still match the HRID: `req status` and `req validate` report files that are elsewhere, and `req sync --what paths` moves them.

There are two layouts, chosen with `subfolders_are_namespaces`.

## Filename layout (default)

Files are directly in the root, named with the full HRID:

```
requirements/
├── .req/
│   └── config.toml
├── USR-001.md
├── SYS-001.md
└── AUTH-USR-001.md
```

## Folder layout

With `subfolders_are_namespaces = true`, there is a folder for each namespace segment and kind. The filename is only the number:

```
requirements/
├── .req/
│   └── config.toml
├── USR/
│   └── 001.md         # USR-001
└── AUTH/
    ├── USR/
    │   └── 001.md     # AUTH-USR-001
    └── SYS/
        └── 001.md     # AUTH-SYS-001
```

## Changing layout

```bash
req config set subfolders_are_namespaces true   # or false
req sync --what paths
```

HRIDs and links do not change.

## Other markdown files

Requirements can share a directory with other documentation. A markdown file is a requirement if its frontmatter has a `_version` field. Other markdown files are skipped.

A file with a `_version` that is not a valid requirement is an error, so a broken requirement is never skipped by mistake.
