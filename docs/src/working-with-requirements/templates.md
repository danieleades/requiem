# Templates

A template provides the body of new requirements. Templates are markdown files in `.req/templates/`, named after the kind they apply to:

```
.req/
├── config.toml
└── templates/
    ├── USR.md
    ├── SYS.md
    └── AUTH-USR.md
```

`req create AUTH-USR` uses the first of these that exists:

1. `AUTH-USR.md`
2. `USR.md`

If neither exists, the body is empty.

The template is only used when neither `--title` nor `--body` is given. The title is then empty, so add it to the file's first heading afterwards.

## Writing a template

Write only the body. `req` adds the first heading, with the HRID, so start your own headings at level 2:

```markdown
## Statement

[Describe the requirement]

## Rationale

[Why is this needed?]

## Acceptance Criteria

- [ ] Criterion 1
```

Changing a template does not affect existing requirements.

For real templates, see [those used by Requiem itself](https://github.com/danieleades/requiem/tree/main/docs/src/requirements/.req/templates).
