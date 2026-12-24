# Human-Readable IDs (HRIDs)

An HRID identifies a requirement in conversation, code and documentation. Its format is:

```
[NAMESPACE-...]KIND-ID
```

| HRID | Namespace | Kind | ID |
|------|-----------|------|----|
| `USR-001` | none | `USR` | 1 |
| `AUTH-USR-001` | `AUTH` | `USR` | 1 |
| `AUTH-LOGIN-SYS-042` | `AUTH`, `LOGIN` | `SYS` | 42 |

- **Namespace** (optional): one or more segments of letters. Upper and lower case are both allowed, and are distinct.
- **Kind**: uppercase letters only.
- **ID**: a positive whole number. It is padded with zeros to the width set by [`digits`](../reference/configuration.md#digits), which is 3 by default. Longer numbers are not cut short.

The HRID is the first word of the file's first heading:

```markdown
# USR-001 Plain Text Storage
```

This is the only place that `req` reads it from. The filename should match (see [Directory Structure](../configuration/directory-structure.md)), but does not set the HRID. To change an HRID, use [`req rename`](../maintaining/correcting-hrids.md).

## Kinds

Any kind is allowed until you register one. After that, only registered kinds are accepted:

```bash
req kind add USR --description "User requirements"
req kind add SYS --description "System requirements"
req kind list
```

Kinds are registered without a namespace: allowing `USR` also allows `AUTH-USR`.

## Namespaces

Namespaces divide a large set of requirements, for example by component. Small projects rarely need them. Include the namespace when you create a requirement:

```bash
req create AUTH-USR --title "Log in with a password"
```

Each combination of namespace and kind is numbered separately. `req create` converts namespaces to uppercase.

## Numbering

`req create` uses the number after the highest existing one, so gaps left by deleted requirements are not filled. If you delete the highest-numbered requirement, its number is used again.
