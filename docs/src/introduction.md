# Introduction

Requiem (package `requirements-manager`, command `req`) is a plain-text requirements management tool. It is a spiritual successor to [Doorstop](https://github.com/doorstop-dev/doorstop), designed to be much faster and to support multiple parents per requirement.

- Requirements are markdown files with YAML frontmatter, so they work with any editor and with Git.
- Requirements link to their parents, tracing detailed specifications back to user needs.
- When a parent changes, its children's links are flagged for review.
- Requirement files can be published with [MdBook](./integration/mdbook.md) and [Sphinx](./integration/sphinx.md).

Requiem is in early development and is not ready for production use. Contributions are welcome on [GitHub](https://github.com/danieleades/requiem).

To get started, [install Requiem](./getting-started/installation.md) and follow the [Quick Start](./getting-started/quick-start.md). For a real example, browse [Requiem's own requirements](./requirements.md).
