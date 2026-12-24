# Linking Requirements

Link a requirement to the parent it helps to satisfy:

```bash
req link SYS-001 USR-001     # child, then parent
req unlink SYS-001 USR-001   # remove the link
```

A requirement can have several parents. You can also link while [creating a requirement](./creating.md#parents), with `--parent`. Parents can be in any namespace.

The link is stored in the child's frontmatter. The parent's file does not change:

```yaml
parents:
- uuid: 4bfeb7d5-d168-44a7-b0f1-e292c1c89b9a
  fingerprint: e533784ff58c16cbf08e436cb06f09e0
  hrid: USR-001
```

- `uuid` identifies the parent.
- `fingerprint` is used to [detect changes](../maintaining/review-workflows.md) to the parent.
- `hrid` is for people to read. [`req sync`](../maintaining/correcting-hrids.md) corrects it if it is out of date.

## Exploring links

```bash
req show SYS-001                        # one requirement, with its parents and children
req list USR-001 --view children        # direct children
req list USR-001 --view descendants     # everything a change could affect
req list SYS-001 --view ancestors       # everything it traces back to
req list --view tree                    # the whole hierarchy
req list --kind USR --leaves            # user requirements with no children
req list --kind SYS --orphans           # system requirements with no parents
```

Add `--output json` or `--output csv` to use the results in other tools.

## Cycles

Links must not form a cycle, such as `USR-001 → SYS-001 → USR-001`. `req link` refuses to create one, but editing files by hand or merging branches can.

Most commands refuse to load requirements that contain a cycle, and show its path:

```
Error: Requirement parent links form a cycle:
  SYS-001 → USR-001 → SYS-002 → SYS-001
Break each cycle by removing one of its links with 'req unlink <CHILD> <PARENT>'
```

`req unlink` and `req validate` still work. Remove the link that is wrong, then run `req validate` again, as breaking one cycle can reveal another.
