# Installation

Requiem is distributed as a Rust crate and can be installed using Cargo, Rust's package manager.

## Prerequisites

You'll need Rust installed on your system. If you don't have it yet:

### Installing Rust

Visit [rustup.rs](https://rustup.rs/) or run:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

After installation, verify Rust is available:

```bash
rustc --version
cargo --version
```

## Installing Requiem

### From crates.io

Once Rust is installed, install Requiem using Cargo:

```bash
cargo install requirements-manager
```

This will download, compile, and install the `req` command-line tool.

### From Source

To install the latest development version from the GitHub repository:

```bash
cargo install --git https://github.com/danieleades/requirements-manager
```

### Verify Installation

Confirm Requiem is installed correctly:

```bash
req --version
```

You should see output like:

```
req 0.1.0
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

## Getting Help

To see all available commands:

```bash
req --help
```

For help with a specific command:

```bash
req create --help
req link --help
```

## Updating Requiem

To update to the latest version:

```bash
cargo install requirements-manager --force
```

The `--force` flag tells Cargo to reinstall even if a version is already present.

## Uninstalling

To remove Requiem:

```bash
cargo uninstall requirements-manager
```

## Next Steps

Now that Requiem is installed, proceed to the [Quick Start Tutorial](./quick-start.md) to learn the basic commands.
