# Configuration Reference

Complete reference for Requiem's `.req/config.toml` configuration file.

## Overview

The `config.toml` file configures Requiem's behavior. It must be located in the `.req` directory in the root of your requirements directory.

### File Location

```
requirements/
├── .req/
│   └── config.toml    ← Configuration file
├── USR-001.md
├── USR-002.md
└── SYS-001.md
```

### File Format

TOML (Tom's Obvious Minimal Language)

### Optional

Configuration file is optional. If absent, Requiem uses defaults.

## Schema Version 1

Current schema version: `1`

### Complete Example

```toml
_version = "1"
allowed_kinds = ["USR", "SYS", "SWR", "TST"]
digits = 3
allow_unrecognised = false
subfolders_are_namespaces = false
```

## Configuration Fields

### `_version` (required)

Schema version for forward/backward compatibility.

**Type**: String (quoted)

**Required**: Yes

**Default**: N/A (must be explicitly specified)

**Valid Values**: `"1"`

**Example**:
```toml
_version = "1"
```

**Purpose**:
- Enables future schema changes
- Allows old Requiem versions to detect incompatible configs
- Allows new Requiem versions to handle old configs

**Validation**:
- Must be present
- Must be quoted string
- Must be `"1"` in current version

### `allowed_kinds`

Restrict which requirement kinds are permitted.

**Type**: Array of strings or inline tables with metadata

**Required**: No

**Default**: `[]` (empty array = all kinds allowed)

**Valid Values**: Array of non-empty strings or tables with keys:
- `kind` (required)
- `description` (optional)

**Example**:
```toml
allowed_kinds = ["USR", "SYS", "SWR", "TST"]
```

**Example with metadata**:
```toml
allowed_kinds = [
  { kind = "USR", description = "User-facing requirements" },
  { kind = "SYS", description = "System behavior and constraints" },
]
```

*NB: metadata is surfaced through both the CLI and the MCP server and is recommended for making the structure of your requirements project more discoverable.*

**Purpose**:
- Enforce project conventions
- Prevent typos (USR vs UST)
- Document allowed requirement types

**Behavior**:

**Empty array (default)**:
```toml
allowed_kinds = []
# OR omit field entirely
```
All kinds accepted: `USR-001`, `SYS-001`, `CUSTOM-001`, etc.

**Non-empty array**:
```toml
allowed_kinds = ["USR", "SYS"]
```
Only listed kinds accepted:
- `req create USR` ✓ Succeeds
- `req create SYS` ✓ Succeeds
- `req create TST` ✗ Fails (TST not in allowed list)

**With namespaces**: kinds are listed without a namespace. Allowing `USR` also allows `AUTH-USR`.

**Examples**:

Aerospace project (DO-178C):
```toml
allowed_kinds = ["URQT", "SRQT", "SWRQT", "HWRQT", "TRQT"]
```

Software project:
```toml
allowed_kinds = ["USR", "SYS", "SWR", "TST", "DOC"]
```

**Validation**:
- Duplicates allowed (but pointless)
- Not case-sensitive: kinds are converted to uppercase

### `digits`

Number of digits in HRID numbering (with zero-padding).

**Type**: Unsigned integer

**Required**: No

**Default**: `3`

**Valid Values**: Any positive integer (typically 3-5)

**Example**:
```toml
digits = 3
```

**Purpose**:
- Control HRID formatting
- Accommodate projects with many requirements per kind

**Behavior**:

**digits = 3** (default):
```
USR-001
USR-002
USR-010
USR-099
USR-100  # Expands beyond 3 digits when needed
USR-1000
```

**digits = 4**:
```
USR-0001
USR-0002
USR-0010
USR-0999
USR-1000
USR-10000  # Expands beyond 4 digits when needed
```

**digits = 2**:
```
USR-01
USR-02
USR-99
USR-100  # Expands beyond 2 digits when needed
```

**Parsing**:
- Requirements can have any number of digits when parsing
- `USR-1`, `USR-01`, `USR-001` all parse as ID 1
- Display/creation uses configured padding

**Recommendations**:
- `digits = 3`: < 1000 requirements per kind (most projects)
- `digits = 4`: 1000-9999 requirements per kind
- `digits = 5`: Very large projects

**Examples**:

Small project:
```toml
digits = 2
```

Medium project (default):
```toml
digits = 3
```

Large project:
```toml
digits = 4
```

### `allow_unrecognised`

Allow markdown files that are not valid requirements.

**Type**: Boolean

**Required**: No

**Default**: `false`

**Valid Values**: `true`, `false`

**Example**:
```toml
allow_unrecognised = true
```

**Purpose**:
- Enable mixing requirements with other documentation
- Control strictness of file validation

**Behavior**:

**allow_unrecognised = false** (default, strict):
```
docs/
├── .req/config.toml
├── USR-001.md     ← Loaded (valid HRID)
├── USR-002.md     ← Loaded (valid HRID)
└── README.md      ← ERROR: Not a valid HRID
```

Error from any command that loads the requirements:
```
Error: Failed to load requirements:
  ./README.md (failed to read file: Expected frontmatter starting with '---')
```

**allow_unrecognised = true** (permissive):
```
docs/
├── .req/config.toml
├── USR-001.md     ← Loaded (valid HRID)
├── USR-002.md     ← Loaded (valid HRID)
└── README.md      ← Ignored (not a valid HRID)
```

No error; `README.md` is silently skipped. Files that are evidently meant to be requirements but cannot be parsed are skipped too, but `req validate` reports them.

**Use Cases**:

**Use `false` (default)**:
- Dedicated requirements directory
- Strict validation desired
- Catch typos in filenames

**Use `true`**:
- Requirements mixed with MdBook/Sphinx content
- Documentation and requirements in same directory
- Legacy projects with existing non-requirement files

**Examples**:

Strict requirements-only:
```toml
_version = "1"
allow_unrecognised = false
```

Mixed documentation:
```toml
_version = "1"
allow_unrecognised = true  # Allow chapter1.md, README.md, etc.
```

**Validation**:
- Must be boolean
- Case-sensitive: `true` or `false` (lowercase)

### `subfolders_are_namespaces`

Control whether subfolder paths contribute to requirement namespaces.

**Type**: Boolean

**Required**: No

**Default**: `false`

**Valid Values**: `true`, `false`

**Example**:
```toml
subfolders_are_namespaces = true
```

**Purpose**:
- Choose between filename-based and path-based directory organization
- Enable cleaner filenames in hierarchical structures
- Align folder structure with namespace hierarchy

**Behavior**:

**subfolders_are_namespaces = false** (default, filename-based):
```
requirements/
├── system-auth-REQ-001.md
└── payment-USR-002.md
```

**subfolders_are_namespaces = true** (path-based):
```
requirements/
├── system/
│   └── auth/
│       ├── REQ/
│       │   └── 001.md           → HRID: system-auth-REQ-001 (from heading)
│       └── USR/
│           └── 002.md           → HRID: system-auth-USR-002 (from heading)
└── payment/
    └── USR/
        └── 003.md               → HRID: payment-USR-003 (from heading)
```

- **HRID Source**: Always from the markdown heading (e.g., `# system-auth-USR-002`)
- **Canonical Path**: `namespace/KIND/ID.md` for new files
- **Folder Structure**: Namespace segments → KIND directory → numeric filename
- **Loading**: Files can exist anywhere, but `req status` and `req validate` report those not at their canonical path
- **Saving New Files**: Written to canonical path structure
- **Existing Files**: Moved by `req sync --what paths`

**Use Cases**:

**Use `false` (default)**:
- A flat directory
- Explicit namespaces in every filename

**Use `true`**:
- Hierarchical component structures
- Folder structure mirrors system architecture
- Cleaner, shorter filenames
- Enforced namespace-folder alignment

**Examples**:

Filename-based:
```toml
_version = "1"
subfolders_are_namespaces = false
```

Path-based (structured hierarchy):
```toml
_version = "1"
subfolders_are_namespaces = true
```

**Migration**:

See [Changing layout](../configuration/directory-structure.md#changing-layout).

**Validation**:
- Must be boolean
- Case-sensitive: `true` or `false` (lowercase)

## Minimal Configuration

Smallest valid configuration:

```toml
_version = "1"
```

All other fields use defaults:
- `allowed_kinds = []` (all kinds allowed)
- `digits = 3`
- `allow_unrecognised = false`
- `subfolders_are_namespaces = false`

## Default Configuration

If `config.toml` is absent, equivalent to:

```toml
_version = "1"
allowed_kinds = []
digits = 3
allow_unrecognised = false
subfolders_are_namespaces = false
```

## Configuration Examples

### Small Project

```toml
_version = "1"
digits = 3
allow_unrecognised = false
```

### Large Project

```toml
_version = "1"
allowed_kinds = ["USR", "SYS", "SWR", "HWR", "TST", "DOC"]
digits = 4  # Expect 1000+ requirements per kind
allow_unrecognised = false
```

### Integrated Documentation

```toml
_version = "1"
allowed_kinds = ["USR", "SYS"]
digits = 3
allow_unrecognised = true  # Allow MdBook/Sphinx files
```

### Migration Project

```toml
_version = "1"
digits = 3
allow_unrecognised = true   # Mixed content during migration
```

### Aerospace (DO-178C)

```toml
_version = "1"
allowed_kinds = ["URQT", "SRQT", "SWRQT", "HWRQT", "TRQT"]
digits = 4
allow_unrecognised = false
```

## Validation

### Parsing Errors

A file that is not valid stops every command, with an error that shows where the problem is. For example, if `_version` is missing:
```
Error: Failed to load config ./.req/config.toml: Failed to parse config file: TOML parse error at line 1, column 1
  |
1 | allowed_kinds = ["USR"]
  | ^
missing field `_version`
```

**Unknown field**:
```toml
_version = "1"
unknown_field = "value"
```
Unknown fields are ignored, so check the spelling of field names.

## Schema Evolution

### Version 1 (Current)

Fields:
- `_version` (required)
- `allowed_kinds` (optional)
- `digits` (optional)
- `allow_unrecognised` (optional)
- `subfolders_are_namespaces` (optional)

## Troubleshooting

### Config Not Recognized

**Problem**: Changes to `config.toml` don't take effect.

**Solution**:
- Ensure the file is `.req/config.toml` in the requirements root directory
- Verify TOML syntax with validator

### Parse Errors

**Problem**: `Failed to parse config file`

**Diagnosis**:
1. Check TOML syntax
2. Ensure strings are quoted
3. Ensure arrays use square brackets
4. Check for typos in field names

**Solution**: Validate TOML:
```bash
# Python
python -c "import sys, toml; toml.load(open('.req/config.toml'))"

# Online validator
# Copy config to https://www.toml-lint.com/
```

### Requirements Rejected

**Problem**: `req create` fails with "kind 'TST' is not allowed"

**Diagnosis**: Check `allowed_kinds` in config.

**Solution**: Add kind to `allowed_kinds` or use empty array:
```toml
allowed_kinds = []  # Allow all kinds
```

### Files Ignored Unexpectedly

**Problem**: Valid requirement files not loaded.

**Solution**: Run `req validate`, or set `allow_unrecognised = false` to get error messages.

## Summary

**Configuration file**:
- Location: `.req/config.toml` in requirements root
- Format: TOML
- Optional: Uses defaults if absent

**Required fields**:
- `_version`: Schema version (currently `"1"`)

**Optional fields**:
- `allowed_kinds`: Restrict requirement kinds (default: `[]`, allow all)
- `digits`: HRID digit padding (default: `3`)
- `allow_unrecognised`: Allow non-HRID files (default: `false`)
- `subfolders_are_namespaces`: Use path-based structure (default: `false`)

**Defaults**:
- All kinds allowed
- 3-digit HRID padding
- Strict file validation (non-HRID files rejected)
- Filename-based directory structure

## Next Steps

- See [CLI Command Reference](./cli.md) for commands affected by configuration
- See [File Format Specification](./file-format.md) for requirement format
- Review [Configuration File](../configuration/config-file.md) for detailed explanations
