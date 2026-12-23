# Cycle Detection

Cycle detection identifies circular dependencies in requirement graphs, which are usually errors that break valid traceability hierarchies.

## What are Cycles?

A cycle occurs when requirements form a circular dependency chain:

```
USR-001 → SYS-001 → SYS-002 → USR-001
```

Requirements form a loop: USR-001 depends on SYS-001, which depends on SYS-002, which depends back on USR-001.

### Why Cycles are Problematic

**Break hierarchy assumptions**:
- Requirements should form a Directed Acyclic Graph (DAG)
- Cycles violate DAG properties

**Logical impossibility**:
- A cannot be satisfied until B is satisfied
- B cannot be satisfied until C is satisfied
- C cannot be satisfied until A is satisfied
- Nothing can be satisfied!

**Review complexity**:
- Changes propagate indefinitely
- Impossible to determine impact

**Compliance issues**:
- Many standards require acyclic traceability
- Auditors expect clear hierarchies

## Example Cycles

### Simple Cycle (2 requirements)

```
USR-001 → SYS-001 → USR-001
```

**Why it happens**: Accidental bi-directional linking.

**Detection**: SYS-001 lists USR-001 as parent; USR-001 lists SYS-001 as parent.

### Complex Cycle (3+ requirements)

```
USR-001 → SYS-001 → SYS-002 → SWR-001 → USR-001
```

**Why it happens**: Accumulation of links over time without oversight.

**Detection**: Following parent chain eventually returns to starting requirement.

### Self-Reference

```
USR-001 → USR-001
```

**Why it happens**: Data entry error.

**Detection**: Requirement lists itself as a parent.

## Finding Cycles

`req link` refuses to create a link that would close a cycle. Cycles can still be introduced by editing files by hand or merging branches.

When the parent links contain a cycle, commands that load requirements refuse to run. They exit with code `1` and show the full path of each cycle, following links from child to parent:

```
Error: Requirement parent links form a cycle:
  SYS-001 → USR-001 → SYS-002 → SYS-001
Break each cycle by removing one of its links with 'req unlink <CHILD> <PARENT>'
```

Two commands still work, so that the cycle can be found and broken:

- `req validate` reports cycles together with all other problems, and exits with code `2`
- `req unlink` removes one of the links

To check only the links, for example in CI:

```bash
req validate --check links
```

Where several cycles share links, breaking one can reveal another. Run `req validate` again after each fix.

`req validate --fix` never breaks a cycle, because it cannot know which link is wrong.

## Breaking Cycles

### Strategy 1: Remove Link

Identify the "weakest" link in the cycle and remove it:

```
USR-001 → SYS-001 → SYS-002 → USR-001
                               ^^^^^^^
                        Remove this link
```

```bash
req unlink SYS-002 USR-001
```

**Criteria for "weakest"**:
- Violates hierarchy (e.g., user requirement depending on system requirement)
- Accidental or incorrect
- Least impactful to remove

### Strategy 2: Reverse Hierarchy

If requirements are at wrong levels, reassign:

```
Before (cycle):
  USR-001 → SYS-001
  SYS-001 → USR-002
  USR-002 → USR-001

After (fixed):
  USR-001, USR-002 → SYS-001
  (SYS-001 now has both as parents; no cycle)
```

### Strategy 3: Introduce Intermediate Requirement

Break cycle by adding a requirement:

```
Before (cycle):
  USR-001 → SYS-001 → USR-001

After (fixed):
  USR-001 → SYS-001 → SYS-002
  (SYS-002 is new, breaks cycle)
```

### Strategy 4: Merge Requirements

If cycle indicates redundancy, merge:

```
Before (cycle):
  REQ-A → REQ-B → REQ-A

After (merged):
  REQ-AB (combines A and B; no cycle)
```

## Next Steps

- See the [CLI reference](../reference/cli.md#validate) for everything `req validate` checks
- See [Coverage Reports](./coverage.md) for traceability analysis
