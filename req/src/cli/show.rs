//! The `req show` command: show detailed information about a requirement.

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process,
};

use clap::Parser;
use jiff::Timestamp;
use req_core::{Directory, Hrid, domain::requirement::Content, storage::directory::Preview};
use tracing::instrument;
use uuid::Uuid;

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
        // Loading a large store takes seconds, so show what one file holds
        // first.
        let preview = if self.edit || !matches!(self.output, OutputFormat::Pretty) {
            None
        } else {
            Directory::preview(&root, &self.hrid)
        };
        if let Some(Preview {
            requirement,
            path,
            config,
        }) = &preview
        {
            let uuid = requirement.uuid();
            let created = requirement.metadata.created;
            let content = &requirement.content;
            write_header(
                &self.hrid,
                uuid,
                created,
                content,
                Some(path),
                config.digits(),
                out,
            )?;
            out.flush()?;
        }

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

        // Display based on output format
        match self.output {
            OutputFormat::Pretty => {
                let path = directory.path_for(req.hrid);
                if preview.is_none_or(|preview| Some(preview.path.as_path()) != path) {
                    write_header(
                        req.hrid,
                        *req.uuid,
                        *req.created,
                        req.content,
                        path,
                        digits,
                        out,
                    )?;
                }
                self.output_links_and_content(&directory, &req, digits, out)?;
            }
            OutputFormat::Json => self.output_json(&directory, &req, digits, out)?,
            OutputFormat::Markdown => self.output_markdown(&directory, &req, out)?,
            OutputFormat::Raw => Self::output_raw(&directory, &self.hrid, out)?,
        }

        Ok(())
    }

    fn output_links_and_content(
        &self,
        directory: &Directory,
        req: &req_core::RequirementView,
        digits: usize,
        out: &mut impl Write,
    ) -> io::Result<()> {
        // Parents
        if !req.parents.is_empty() {
            writeln!(out, "\n{}", "Parents".dim())?;
            let suspect_links = directory.suspect_links();
            for (parent_uuid, parent_info) in &req.parents {
                // Check if this link is suspect
                let is_suspect = suspect_links
                    .iter()
                    .any(|link| link.child_uuid == *req.uuid && link.parent_uuid == *parent_uuid);

                let indicator = if is_suspect { " ⚠️" } else { "" };
                writeln!(
                    out,
                    "  • {} ({}){indicator}",
                    parent_info.hrid.display(digits),
                    parent_uuid
                )?;
            }
        }

        // Children
        if !req.children.is_empty() {
            writeln!(out, "\n{}", "Children".dim())?;
            for child_uuid in &req.children {
                if let Some(child) = directory.find_by_uuid(*child_uuid) {
                    writeln!(out, "  • {} ({})", child.hrid.display(digits), child_uuid)?;
                }
            }
        }

        // Content
        if self.with_content && !req.content.body.is_empty() {
            writeln!(out, "\n{}", "Content".dim())?;
            writeln!(out, "{}", req.content.body)?;
        }
        Ok(())
    }

    fn output_json(
        &self,
        directory: &Directory,
        req: &req_core::RequirementView,
        digits: usize,
        out: &mut impl Write,
    ) -> anyhow::Result<()> {
        use serde_json::json;

        let parents: Vec<_> = req
            .parents
            .iter()
            .map(|(uuid, info)| {
                json!({
                    "uuid": uuid.to_string(),
                    "hrid": info.hrid.display(digits).to_string(),
                    "fingerprint": info.fingerprint
                })
            })
            .collect();

        let children: Vec<_> = req
            .children
            .iter()
            .map(|uuid| {
                let hrid = directory.find_by_uuid(*uuid).map_or_else(
                    || "unknown".to_string(),
                    |r| r.hrid.display(digits).to_string(),
                );
                json!({
                    "uuid": uuid.to_string(),
                    "hrid": hrid
                })
            })
            .collect();

        let path = directory
            .path_for(req.hrid)
            .map(|p| p.to_string_lossy().to_string());

        let ns = req.hrid.namespace();
        let mut output = json!({
            "hrid": req.hrid.display(digits).to_string(),
            "kind": req.hrid.kind(),
            "uuid": req.uuid.to_string(),
            "created": req.created.to_string(),
            "title": req.content.title,
            "tags": req.content.tags,
            "parents": parents,
            "children": children,
            "path": path,
        });

        if !ns.is_empty() {
            output["namespace"] = json!(ns);
        }

        if self.with_content {
            output["body"] = json!(req.content.body);
        }

        writeln!(out, "{}", serde_json::to_string_pretty(&output)?)?;
        Ok(())
    }

    fn output_markdown(
        &self,
        directory: &Directory,
        req: &req_core::RequirementView,
        out: &mut impl Write,
    ) -> io::Result<()> {
        // Output as markdown that could be used in documentation
        writeln!(
            out,
            "# {} {}\n",
            req.hrid.display(directory.config().digits()),
            req.content.title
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

        if !req.parents.is_empty() {
            writeln!(out, "\n## Parents\n")?;
            for (_uuid, info) in &req.parents {
                let hrid_display = info.hrid.display(directory.config().digits());
                writeln!(out, "- [{hrid_display}]({hrid_display}.md)")?;
            }
        }

        if !req.children.is_empty() {
            writeln!(out, "\n## Children\n")?;
            for child_uuid in &req.children {
                if let Some(child) = directory.find_by_uuid(*child_uuid) {
                    let hrid_display = child.hrid.display(directory.config().digits());
                    writeln!(out, "- [{hrid_display}]({hrid_display}.md)")?;
                }
            }
        }

        if self.with_content && !req.content.body.is_empty() {
            writeln!(out, "\n## Content\n")?;
            writeln!(out, "{}", req.content.body)?;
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

/// Write the part of the pretty output that doesn't depend on other
/// requirements.
fn write_header(
    hrid: &Hrid,
    uuid: Uuid,
    created: Timestamp,
    content: &Content,
    path: Option<&Path>,
    digits: usize,
    out: &mut impl Write,
) -> io::Result<()> {
    // Header
    writeln!(out, "# {}", hrid.display(digits))?;
    writeln!(out, "{}\n", content.title)?;

    // Metadata
    writeln!(out, "{}", "Metadata".dim())?;
    writeln!(out, "  Kind:      {}", hrid.kind())?;
    let ns = hrid.namespace();
    if !ns.is_empty() {
        writeln!(out, "  Namespace: {}", ns.join("-"))?;
    }
    writeln!(out, "  UUID:      {uuid}")?;
    writeln!(out, "  Created:   {created}")?;

    // File path
    if let Some(path) = path {
        writeln!(out, "  Path:      {}", path.display())?;
    }

    // Tags
    if !content.tags.is_empty() {
        writeln!(out, "\n{}", "Tags".dim())?;
        for tag in &content.tags {
            writeln!(out, "  • {tag}")?;
        }
    }
    Ok(())
}
