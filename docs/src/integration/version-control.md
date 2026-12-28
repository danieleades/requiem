# Version Control and CI

Requirements are text files, so they can be branched, diffed, reviewed and tagged like code. Commit the `.req/` directory along with them. Git ignores the [cache](../configuration/config-file.md#cache-optional) in it.

## Changing requirements

- Commit a changed requirement together with its [reviewed](../maintaining/review-workflows.md) children.
- Use `req rename` rather than `mv`. See [Renaming and Moving](../maintaining/correcting-hrids.md).
- Never change a UUID, as links depend on it.

## Merging branches

Merging can cause problems even if Git reports no conflicts, so run `req validate` afterwards.

- **Two branches created the same HRID.** Git reports a conflict, as both added the same file. Keep one version there, and save the other in a new file with an unused HRID in its first heading. Then run `req sync --what all`, which corrects the filename and any links.
- **Both branches changed a requirement's `parents`.** Keep the entries from both sides.
- **The links form a cycle.** [Remove one of them](../working-with-requirements/linking.md#cycles).

## CI

`req validate` runs all checks and exits with code `2` if it finds a problem. For example, in GitHub Actions:

```yaml
name: Requirements

on: [push, pull_request]

jobs:
  validate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - run: cargo install requirements-manager --locked
      - run: req --root requirements validate
```

To run the same check before each commit, save this as `.git/hooks/pre-commit` and make it executable:

```bash
#!/bin/sh
exec req --root requirements validate
```
