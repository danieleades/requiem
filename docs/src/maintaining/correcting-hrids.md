# Renaming and Moving

## Renaming

To change a requirement's HRID, use `req rename`:

```bash
req rename USR-001 AUTH-USR-001
```

This changes the heading, moves the file to match, and updates the HRID stored in each child. Links are not affected, because they use UUIDs. Add `--yes` to skip the confirmation.

Do not rename with `mv`. The HRID is in the file's first heading, so renaming the file does not change it.

References in other text, such as code comments, are not updated.

## Moving

`req move` moves a requirement to a new path, relative to the root:

```bash
req move USR-001 AUTH-USR-001.md
```

The new path sets the HRID, so this can also rename the requirement. The path must be one that `req` can read an HRID from; see [Directory Structure](../configuration/directory-structure.md).

## Deleting

```bash
req delete USR-001
```

This refuses to delete a requirement that has children, unless you say what to do with them:

- `--orphan` keeps the children and removes their links to it
- `--cascade` also deletes descendants that would be left with no parents

Add `--dry-run` to see how many requirements would be deleted.

## Repairing drift

Editing headings by hand, moving files or merging branches can leave stored parent HRIDs or file paths out of date. `req sync` repairs them:

```bash
req sync                # update stored parent HRIDs
req sync --what paths   # move files to the paths that match their HRIDs
req sync --what all     # both
```

Add `--check` to change nothing and exit with code `2` if anything is out of date, or `--dry-run` to preview the changes.
