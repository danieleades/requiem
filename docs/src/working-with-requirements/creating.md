# Creating Requirements

```bash
req create USR --title "Export data" --body "Users shall be able to export data as CSV."
```

This prints the new HRID and creates its file:

```
Added requirement USR-001
```

The number is [assigned automatically](./hrids.md#numbering). To add a namespace, put it before the kind, as in `req create AUTH-USR`.

`--title` (`-t`) and `--body` (`-b`) are optional. If you leave out both, the body comes from a [template](./templates.md), if there is one. You can then edit the file in any editor, or with `req show USR-001 --edit`, which opens it in `$EDITOR`.

## Parents

Use `--parent` (`-p`) to [link](./linking.md) the new requirement to existing ones:

```bash
req create SYS --title "CSV writer" --parent USR-001,USR-002
```

Separate several parents with commas and no spaces, or repeat the option.

## Tags

There is no option for tags. Add them to the [frontmatter](./file-format.md) by hand:

```yaml
tags:
- security
```

`req list --tag security` then finds the requirement.

## Writing good requirements

- Cover one thing in each requirement.
- Make it testable: "respond within 200 ms", not "be fast".
- Use "shall" for what is mandatory, "should" for what is recommended.
- Say what is needed, and leave how to do it to the design.
