# Core Concepts

## Requirements

A requirement is a statement of something a system must do or be. In Requiem, each one is a markdown file with a title, a body and optional tags. See [Requirement File Format](./working-with-requirements/file-format.md).

Every requirement has two identifiers:

- A **UUID**, which never changes. Links use it.
- A **human-readable ID (HRID)**, such as `USR-001`, for people. It can be changed with `req rename` without breaking links.

## Kinds

The letters before the number in an HRID are the requirement's **kind**. Kinds usually stand for levels of detail, for example:

- `USR`: what users need
- `SYS`: what the system must do to meet those needs

You choose the kinds. See [Human-Readable IDs](./working-with-requirements/hrids.md).

## Links

A requirement can link to one or more **parents**: the requirements it helps to satisfy. For example, a logging requirement might serve both debugging and auditing needs:

```
USR-001 (Debugging) ─┐
                     ├─ SYS-001 (Logging)
USR-002 (Auditing)  ─┘
```

Links are stored in the child's file. They must not form a cycle. See [Linking Requirements](./working-with-requirements/linking.md).

## Fingerprints and suspect links

Each link stores a **fingerprint**: a hash of the parent's body and tags when the link was made or last reviewed. If the parent's body or tags change, the fingerprints no longer match and the link becomes **suspect**. This tells you to check whether the child is still correct. See [Reviewing Changes](./maintaining/review-workflows.md).
