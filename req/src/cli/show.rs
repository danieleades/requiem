//! The `req show` command: show detailed information about a requirement.

use std::{
    io::{self, Write},
    path::PathBuf,
    process,
};

use clap::Parser;
use req_core::{Directory, Hrid, Outline, Requirement};
use tracing::instrument;

use super::terminal::Colorize;

#[derive(Debug, Parser)]
#[command(about = "Display detailed information about a requirement")]
pub struct Show {
    /// The human-readable ID of the requirement to display
    #[clap(value_parser = super::parse_hrid)]
    hrid: Hrid,

    /// Output format
    #[arg(long, value_name = "FORMAT", default_value = "pretty")]
    output: OutputFormat,

    /// Include full markdown content in output
    #[arg(long)]
    with_content: bool,

    /// Open requirement in EDITOR
    #[arg(long)]
    edit: bool,
}

#[derive(Debug, Clone, Copy, Default, clap::ValueEnum)]
enum OutputFormat {
    #[default]
    Pretty,
    Json,
    Markdown,
    Raw,
}

impl Show {
    #[instrument(level = "debug", skip(self, out))]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<()> {
        let directory = Directory::new(root)?;
        let digits = directory.config().digits();

        // Find the requirement
        let Some(req) = directory.find_by_hrid(&self.hrid) else {
            anyhow::bail!("Requirement {} not found", self.hrid.display(digits));
        };

        // Handle --edit flag
        if self.edit {
            return Self::edit_requirement(&directory, &self.hrid);
        }

        let requirement = if self.with_content {
            Some(directory.read(req)?)
        } else {
            None
        };
        let body = requirement.as_ref().map(Requirement::body);

        // Display based on output format
        match self.output {
            OutputFormat::Pretty => Self::output_pretty(&directory, req, body, digits, out)?,
            OutputFormat::Json => Self::output_json(&directory, req, body, digits, out)?,
            OutputFormat::Markdown => Self::output_markdown(&directory, req, body, out)?,
            OutputFormat::Raw => Self::output_raw(&directory, &self.hrid, out)?,
        }

        Ok(())
    }

    fn output_pretty(
        directory: &Directory,
        req: &Outline,
        body: Option<&str>,
        digits: usize,
        out: &mut impl Write,
    ) -> io::Result<()> {
        // Header
        writeln!(out, "# {}", req.hrid.display(digits))?;
        writeln!(out, "{}\n", req.title)?;

        // Metadata
        writeln!(out, "{}", "Metadata".dim())?;
        writeln!(out, "  Kind:      {}", req.hrid.kind())?;
        let ns = req.hrid.namespace();
        if !ns.is_empty() {
            writeln!(out, "  Namespace: {}", ns.join("-"))?;
        }
        writeln!(out, "  UUID:      {}", req.uuid)?;
        writeln!(out, "  Created:   {}", req.created)?;

        // File path
        if let Some(path) = directory.path_for(&req.hrid) {
            writeln!(out, "  Path:      {}", path.display())?;
        }

        // Tags
        if !req.tags.is_empty() {
            writeln!(out, "\n{}", "Tags".dim())?;
            for tag in &req.tags {
                writeln!(out, "  • {tag}")?;
            }
        }

        // Parents
        let parents = directory.parents(req.uuid);
        if !parents.is_empty() {
            writeln!(out, "\n{}", "Parents".dim())?;
            for link in parents {
                let is_suspect = directory
                    .find_by_uuid(link.uuid)
                    .is_none_or(|parent| parent.fingerprint != link.fingerprint);
                let indicator = if is_suspect { " ⚠️" } else { "" };
                writeln!(
                    out,
                    "  • {} ({}){indicator}",
                    link.hrid.display(digits),
                    link.uuid
                )?;
            }
        }

        // Children
        let children = directory.children(req.uuid);
        if !children.is_empty() {
            writeln!(out, "\n{}", "Children".dim())?;
            for child in children {
                writeln!(out, "  • {} ({})", child.hrid.display(digits), child.uuid)?;
            }
        }

        // Content
        if let Some(body) = body.filter(|body| !body.is_empty()) {
            writeln!(out, "\n{}", "Content".dim())?;
            writeln!(out, "{body}")?;
        }
        Ok(())
    }

    fn output_json(
        directory: &Directory,
        req: &Outline,
        body: Option<&str>,
        digits: usize,
        out: &mut impl Write,
    ) -> anyhow::Result<()> {
        use serde_json::json;

        let parents: Vec<_> = directory
            .parents(req.uuid)
            .into_iter()
            .map(|link| {
                json!({
                    "uuid": link.uuid.to_string(),
                    "hrid": link.hrid.display(digits).to_string(),
                    "fingerprint": link.fingerprint
                })
            })
            .collect();

        let children: Vec<_> = directory
            .children(req.uuid)
            .into_iter()
            .map(|child| {
                json!({
                    "uuid": child.uuid.to_string(),
                    "hrid": child.hrid.display(digits).to_string()
                })
            })
            .collect();

        let path = directory
            .path_for(&req.hrid)
            .map(|p| p.to_string_lossy().to_string());

        let ns = req.hrid.namespace();
        let mut output = json!({
            "hrid": req.hrid.display(digits).to_string(),
            "kind": req.hrid.kind(),
            "uuid": req.uuid.to_string(),
            "created": req.created.to_string(),
            "title": req.title,
            "tags": req.tags,
            "parents": parents,
            "children": children,
            "path": path,
        });

        if !ns.is_empty() {
            output["namespace"] = json!(ns);
        }

        if let Some(body) = body {
            output["body"] = json!(body);
        }

        writeln!(out, "{}", serde_json::to_string_pretty(&output)?)?;
        Ok(())
    }

    fn output_markdown(
        directory: &Directory,
        req: &Outline,
        body: Option<&str>,
        out: &mut impl Write,
    ) -> io::Result<()> {
        // Output as markdown that could be used in documentation
        writeln!(
            out,
            "# {} {}\n",
            req.hrid.display(directory.config().digits()),
            req.title
        )?;

        // Metadata table
        writeln!(out, "| Property | Value |")?;
        writeln!(out, "| --- | --- |")?;
        writeln!(out, "| Kind | {} |", req.hrid.kind())?;
        let ns = req.hrid.namespace();
        if !ns.is_empty() {
            writeln!(out, "| Namespace | {} |", ns.join("-"))?;
        }
        writeln!(out, "| UUID | `{}` |", req.uuid)?;
        writeln!(out, "| Created | {} |", req.created)?;

        for (heading, hrids) in [
            (
                "Parents",
                directory
                    .parents(req.uuid)
                    .into_iter()
                    .map(|link| link.hrid.clone())
                    .collect(),
            ),
            ("Children", directory.children_of(&req.hrid)),
        ] {
            if !hrids.is_empty() {
                writeln!(out, "\n## {heading}\n")?;
                for hrid in hrids {
                    let hrid = hrid.display(directory.config().digits());
                    writeln!(out, "- [{hrid}]({hrid}.md)")?;
                }
            }
        }

        if let Some(body) = body.filter(|body| !body.is_empty()) {
            writeln!(out, "\n## Content\n")?;
            writeln!(out, "{body}")?;
        }
        Ok(())
    }

    fn output_raw(directory: &Directory, hrid: &Hrid, out: &mut impl Write) -> anyhow::Result<()> {
        // Output the raw markdown file content
        let Some(path) = directory.path_for(hrid) else {
            anyhow::bail!("Path not found for requirement");
        };

        let content = std::fs::read_to_string(path)?;
        write!(out, "{content}")?;
        Ok(())
    }

    fn edit_requirement(directory: &Directory, hrid: &Hrid) -> anyhow::Result<()> {
        let Some(path) = directory.path_for(hrid) else {
            anyhow::bail!("Path not found for requirement");
        };

        // Get editor from environment
        let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vim".to_string());

        // Launch editor
        let status = process::Command::new(&editor)
            .arg(path)
            .status()
            .map_err(|e| anyhow::anyhow!("Failed to launch editor '{editor}': {e}"))?;

        if !status.success() {
            anyhow::bail!("Editor exited with non-zero status");
        }

        Ok(())
    }
}
