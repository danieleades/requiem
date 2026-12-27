# Using with MdBook

[MdBook](https://github.com/rust-lang/mdBook) builds a website from markdown files. This guide is itself an example: the pages under [Requiem's Own Requirements](../requirements.md) are requirement files. There is also a [minimal example](https://github.com/danieleades/requiem/tree/main/examples/mdbook) in the repository.

## Setup

1. Install MdBook and a preprocessor that removes the YAML frontmatter from pages:

   ```bash
   cargo install mdbook mdbook-yml-header
   ```

2. Enable the preprocessor in `book.toml`:

   ```toml
   [preprocessor.yml-header]
   ```

3. Put the requirements inside the book's `src` directory. The book's other pages can be in the same directory, as [they are skipped](../configuration/directory-structure.md#other-markdown-files).

## Generated navigation

MdBook only includes pages listed in `SUMMARY.md`. Requiem can maintain the list of requirements for you. Add these markers where the list should go:

```markdown
<!-- requiem:summary:start -->
<!-- requiem:summary:end -->
```

Then generate the list, and run the command again whenever requirements are added, renamed, retitled or removed:

```bash
req --root src export summary
```

This adds an entry for each requirement, grouped by namespace and kind:

```markdown
<!-- requiem:summary:start -->
- [SYS]()
  - [SYS-001: Password Storage](./SYS-001.md)
  - [SYS-002: Failed Sign-In Limit](./SYS-002.md)
- [USR]()
  - [USR-001: Sign In](./USR-001.md)
  - [USR-002: Account Protection](./USR-002.md)
<!-- requiem:summary:end -->
```

Nothing outside the markers is changed. If `SUMMARY.md` is not in the requirements root, give its path:

```bash
req --root src/requirements export summary --file src/SUMMARY.md
```

In CI, add `--check` to change nothing and exit with code `2` if the list is out of date.

## Referring to requirements

Link to a requirement's page, or embed its text:

```markdown
See [USR-001](./USR-001.md).

\{{#include ./USR-001.md}}
```

The preprocessor also removes the frontmatter of embedded requirements.
