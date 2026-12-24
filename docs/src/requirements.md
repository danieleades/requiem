# Example: Requiem's Own Requirements

Requiem manages its own requirements. They specify what the tool does, and serve as a real example.

They are organised into three namespaces, matching the workspace crates:

- **CORE**: the domain and storage library (`req-core`)
- **CLI**: the `req` command-line tool
- **MCP**: the Model Context Protocol server (`req-mcp`)

Within each namespace, requirements follow a hierarchy of kinds:

- **USR** (User Requirements): **what** users need from the tool, e.g. [CORE-USR-001: Plain Text Storage](./requirements/CORE/USR/001.md)
- **SYS** (System Requirements): **how** the system meets user needs, e.g. [CORE-SYS-001: Markdown File Format with YAML Frontmatter](./requirements/CORE/SYS/001.md)
- **SPC** (Specifications): detailed design for features that need it, e.g. [CLI-SPC-002: Requirement Listing CLI Experience](./requirements/CLI/SPC/002.md)
- **DFT** (Defects): recorded deviations between requirements and implementation

Browse them from the sidebar, or start with an overview:

- [User Requirements Overview](./requirements/user-requirements.md)
- [System Requirements Overview](./requirements/system-requirements.md)

The sidebar entries are generated with [`req export summary`](./integration/mdbook.md#generated-navigation).

For an example of links, [CORE-USR-006: Requirement Templates](./requirements/CORE/USR/006.md) has child system requirements covering [template storage](./requirements/CORE/SYS/011.md), [default application](./requirements/CORE/SYS/012.md), [CLI overrides](./requirements/CLI/SYS/013.md), [template format](./requirements/CORE/SYS/014.md) and [namespace-specific templates](./requirements/CORE/SYS/015.md).
