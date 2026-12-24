# Using with Sphinx

[Sphinx](https://www.sphinx-doc.org/) can include requirement files by using the [MyST Parser](https://myst-parser.readthedocs.io/) extension, which adds markdown support. MyST treats the YAML frontmatter as metadata and does not show it. There is a [working example](https://github.com/danieleades/requiem/tree/main/examples/sphinx) in the repository.

## Setup

1. Install Sphinx and MyST Parser:

   ```bash
   pip install sphinx myst-parser
   ```

2. Enable the extension in `conf.py`:

   ```python
   extensions = ["myst_parser"]
   ```

3. Keep the requirements in their own directory, for example `requirements/`, and list them in `index.md`. With `:glob:`, new requirements are included automatically:

   ````markdown
   ```{toctree}
   :glob: true

   requirements/*
   ```
   ````

   With the [folder layout](../configuration/directory-structure.md#folder-layout), use `requirements/**` instead.

Each requirement becomes a page, titled with its HRID and title.

## Referring to requirements

Link to a requirement's page, or embed its text:

````markdown
See {doc}`requirements/USR-001`.

```{include} requirements/USR-001.md
```
````
