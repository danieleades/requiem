# MdBook

Requiem can be used alongside MdBook. This example has two user requirements (`USR`) and two system requirements (`SYS`). `SYS-002` has both user requirements as parents.

Requiem skips the files in `src/` that are not requirements. One of them, `src/introduction.md`, links to a requirement and embeds another.

## Checking the Requirements

```sh
req --root src validate
```

## Generated Navigation

`src/SUMMARY.md` contains a marker-delimited section that Requiem keeps in sync with the requirements on disk:

```markdown
<!-- requiem:summary:start -->
<!-- requiem:summary:end -->
```

Regenerate it after adding, renaming, retitling or removing requirements:

```sh
req --root src export summary
```

Content outside the markers is never touched, so requirements can share the summary with hand-written chapters. In CI, `req --root src export summary --check` fails the build if the navigation has drifted.

## Frontmatter

MdBook does not parse YAML frontmatter natively, so this example uses the [`mdbook-yml-header`](https://crates.io/crates/mdbook-yml-header) preprocessor to strip it from rendered pages.

## Building the Example

First, install MdBook and the frontmatter preprocessor:

```sh
cargo install mdbook mdbook-yml-header
```

Then build the book:

```sh
mdbook build
```
