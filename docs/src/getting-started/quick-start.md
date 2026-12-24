# Quick Start

This tutorial creates two linked requirements, then reviews a change to one of them.

## Set up

```bash
mkdir my-requirements
cd my-requirements
req init
req kind add USR SYS
```

`req init` creates `.req/config.toml` and an empty `.req/templates/` directory. `req kind add` is optional: it limits the project to these [kinds](../core-concepts.md#kinds) of requirement.

## Create requirements

Create a user requirement:

```bash
req create USR --title "Log in" --body "Users shall be able to log in with a password."
```

```
Added requirement USR-001
```

Then create a system requirement, with the user requirement as its parent:

```bash
req create SYS --parent USR-001 --title "Hash passwords" --body "The system shall store only salted hashes of passwords."
```

`SYS-001.md` now contains:

```markdown
---
_version: '1'
uuid: 81e63bac-4035-47b5-b273-ac13e47a2ff6
created: 2025-07-22T13:14:40.510075462Z
parents:
- uuid: 4bfeb7d5-d168-44a7-b0f1-e292c1c89b9a
  fingerprint: e533784ff58c16cbf08e436cb06f09e0
  hrid: USR-001
---
# SYS-001 Hash passwords

The system shall store only salted hashes of passwords.
```

You can edit the title and body in any text editor. See [Requirement File Format](../working-with-requirements/file-format.md) for the other fields.

## Explore

```bash
req status              # counts, and anything that needs attention
req list                # all requirements
req list --view tree    # the hierarchy
req show SYS-001        # one requirement
```

## Review a change

Edit the body of `USR-001.md`, for example to add "or a passkey". `SYS-001` was written for the old text, so its link is now suspect:

```bash
req review
```

Check whether `SYS-001` needs to change too, then accept the link:

```bash
req review --accept --child SYS-001 --parent USR-001
```

## Next steps

- [Core Concepts](../core-concepts.md)
- [Creating Requirements](../working-with-requirements/creating.md)
- [Version Control and CI](../integration/version-control.md)
