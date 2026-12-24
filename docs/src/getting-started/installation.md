# Installation

Requiem is installed with Cargo, Rust's package manager. If you don't have it, [install Rust](https://rustup.rs/) first.

```bash
cargo install requirements-manager
```

This installs the `req` command. Run it again to update.

If a command in this guide is missing, the guide is newer than the release. Install the latest version from GitHub instead:

```bash
cargo install --git https://github.com/danieleades/requiem requirements-manager
```

Check that it works, and see the available commands:

```bash
req --version
req --help
```

## Shell Completions

`req complete <SHELL>` prints a script that lets your shell complete commands, options and their fixed values with Tab. To complete HRIDs too, see [below](#completing-hrids).

Bash (needs the `bash-completion` package):

```bash
mkdir -p ~/.local/share/bash-completion/completions
req complete bash > ~/.local/share/bash-completion/completions/req
```

Zsh:

```zsh
mkdir -p ~/.zfunc
req complete zsh > ~/.zfunc/_req
```

Then add this to `~/.zshrc`, before any existing call to `compinit`:

```zsh
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

Fish:

```fish
mkdir -p ~/.config/fish/completions
req complete fish > ~/.config/fish/completions/req.fish
```

PowerShell (add to your `$PROFILE`):

```powershell
req complete powershell | Out-String | Invoke-Expression
```

Elvish (add to `~/.config/elvish/rc.elv`):

```elvish
eval (req complete elvish | slurp)
```

Open a new shell to start using them. Except in PowerShell and Elvish, run the command again after upgrading `req`.

### Completing HRIDs

This is experimental and may change or be removed in any release. Install `req` with the feature enabled, then set up completion as above:

```bash
cargo install requirements-manager --locked --features unstable-hrid-completion
```

HRIDs come from the current directory, or from `--root` if the command includes it.
