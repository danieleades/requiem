# req

The command-line tool for [Requiem](https://github.com/danieleades/requiem), a plain-text requirements manager. Requirements are markdown files with YAML frontmatter, linked to their parents.

```bash
cargo install requirements-manager
```

```bash
req init
req create USR --title "User Login"
req create SYS --parent USR-001 --title "Authentication Service"
req list --view tree
req validate
```

See the [documentation](https://danieleades.github.io/requiem/) for a guide, or run `req --help`.

## License

MIT
