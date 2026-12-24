# Sphinx

Requiem can be used alongside Sphinx. This example keeps its requirements in their own directory, `requirements/`.

## Building the Example

Requires the [UV package manager](https://docs.astral.sh/uv/getting-started/installation/).

To build the book:

```sh
uv run make html
```

## File Format

Since Requiem uses Markdown files, you will need to configure Sphinx to support Markdown as well as the default reStructuredText. You can do this by adding the [Myst Parser](https://myst-parser.readthedocs.io/en/latest/) plugin, as per this example.
