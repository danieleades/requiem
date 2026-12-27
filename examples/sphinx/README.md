# Sphinx

Requiem can be used alongside Sphinx. This example keeps its requirements in their own directory, `requirements/`. It has two user requirements (`USR`) and two system requirements (`SYS`). `SYS-002` has both user requirements as parents.

`index.md` links to a requirement and embeds another. Its `toctree` uses `:glob:`, so new requirements are included automatically.

## Checking the Requirements

```sh
req --root requirements validate
```

## Building the Example

Requires the [UV package manager](https://docs.astral.sh/uv/getting-started/installation/).

To build the site:

```sh
uv run make html
```

## File Format

Since Requiem uses Markdown files, you will need to configure Sphinx to support Markdown as well as the default reStructuredText. You can do this by adding the [Myst Parser](https://myst-parser.readthedocs.io/en/latest/) plugin, as per this example.
