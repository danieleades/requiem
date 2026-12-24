# Reviewing Changes

When a requirement changes, its children may no longer be correct. Requiem finds these children by comparing fingerprints.

## Fingerprints

A fingerprint is an xxHash3 128-bit hash of a requirement's **body and tags**. Each link stores the parent's fingerprint from when the link was created or last reviewed. If it no longer matches the parent, the link is **suspect**.

Changing a requirement's title, HRID, parents or creation time does not affect its fingerprint. Neither do blank lines at the start or end of the body, but any other change to whitespace does.

## Workflow

1. Edit the parent, then list the suspect links:

   ```bash
   req review
   ```

2. Read each child and update it if needed. If its body changes, its own children become suspect too.

3. Accept the links you have reviewed. This stores the parent's new fingerprint in the child:

   ```bash
   req review --accept --child SYS-001 --parent USR-001   # one link
   req review --accept --all                              # every suspect link
   req review --accept --all --parent USR-001             # only links to one parent
   ```

4. Commit the changes together.

`--accept` asks for confirmation unless you add `--yes`. Use `--dry-run` to see which links would be accepted.

`req review` exits with code `2` if there are suspect links, so it can be used [in CI](../integration/version-control.md#ci). See the [CLI reference](../reference/cli.md#review) for filters and all exit codes.

## Missing parents

A link whose parent no longer exists is also suspect, but cannot be accepted. Restore the parent, or remove its entry from the child's `parents` by hand. To avoid this, delete requirements with [`req delete`](./correcting-hrids.md#deleting).
