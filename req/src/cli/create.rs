//! The `req create` command: create a new requirement.

use std::{io::Write, path::PathBuf};

use req_core::{Directory, Hrid};
use tracing::instrument;

use crate::cli::parse_hrid;

#[derive(Debug, clap::Parser)]
pub struct Command {
    /// The kind of requirement to create, optionally with namespace.
    ///
    /// Accepts a dash-separated list where the last token is the kind
    /// and any preceding tokens form the namespace.
    ///
    /// Examples:
    /// - 'USR' creates a requirement with kind USR and no namespace
    /// - 'SYSTEM-AUTH-USR' creates a requirement with namespace [SYSTEM, AUTH]
    ///   and kind USR
    ///
    /// The kind is converted to uppercase; the namespace keeps its case.
    kind: String,

    /// The human-readable IDs of the parent requirements.
    #[clap(long, short, value_delimiter = ',', value_parser = parse_hrid)]
    parent: Vec<Hrid>,

    /// The title of the requirement (will be formatted as a markdown heading).
    #[clap(long, short)]
    title: Option<String>,

    /// The body text of the requirement.
    #[clap(long, short)]
    body: Option<String>,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<()> {
        let mut directory = Directory::new(root)?;
        let digits = directory.config().digits();

        // Construct content from title and body
        let content = match (&self.title, &self.body) {
            (Some(title), Some(body)) => format!("# {title}\n\n{body}"),
            (Some(title), None) => format!("# {title}"),
            (None, Some(body)) => body.clone(),
            (None, None) => String::new(),
        };

        // The last token is the kind, everything before it is the namespace.
        let mut namespace: Vec<String> = self
            .kind
            .split('-')
            .map(|token| token.trim().to_string())
            .collect();
        let kind = namespace
            .pop()
            .expect("split yields at least one token")
            .to_uppercase();

        let requirement = directory.add_requirement_with_namespace(namespace, &kind, content)?;

        for parent in &self.parent {
            // TODO: the linkage should be done before the requirement is saved
            // by the 'add_requirement' method to avoid unnecessary IO.
            directory.link_requirement(requirement.hrid(), parent)?;
        }
        directory.flush()?;

        writeln!(
            out,
            "Added requirement {}",
            requirement.hrid().display(digits)
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use req_core::{Directory, RequirementView};
    use tempfile::tempdir;

    use super::Command;

    fn find_with_kind<'a>(directory: &'a Directory, kind: &'a str) -> RequirementView<'a> {
        directory
            .requirements()
            .find(|req| req.hrid.kind() == kind)
            .expect("expected requirement for kind")
    }

    #[test]
    fn create_run_creates_namespaced_requirement() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();

        let create = Command {
            kind: "SYSTEM-AUTH-USR".to_string(),
            parent: Vec::new(),
            title: Some("Namespaced Requirement".to_string()),
            body: Some("test body".to_string()),
        };

        create
            .run(root.clone(), &mut std::io::sink())
            .expect("create command should succeed");

        let directory = Directory::new(root).expect("failed to load directory");

        // Find the requirement by kind USR with namespace SYSTEM-AUTH
        let requirements: Vec<_> = directory
            .requirements()
            .filter(|r| r.hrid.kind() == "USR" && r.hrid.namespace() == ["SYSTEM", "AUTH"])
            .map(req_core::RequirementView::into_requirement)
            .collect();

        assert_eq!(requirements.len(), 1);
        let req = &requirements[0];

        // Verify namespace and kind
        assert_eq!(req.hrid().namespace(), &["SYSTEM", "AUTH"]);
        assert_eq!(req.hrid().kind(), "USR");
        assert_eq!(req.title(), "Namespaced Requirement");
    }

    #[test]
    fn create_run_uses_template_when_no_content_provided() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let template_dir = root.join(".req").join("templates");
        std::fs::create_dir_all(&template_dir).unwrap();
        std::fs::write(template_dir.join("USR.md"), "## Template body").unwrap();

        let create = Command {
            kind: "USR".to_string(),
            parent: Vec::new(),
            title: None,
            body: None,
        };

        create
            .run(root.clone(), &mut std::io::sink())
            .expect("create command should succeed");

        let directory = Directory::new(root).expect("failed to load directory");
        let child = find_with_kind(&directory, "USR");
        assert_eq!(child.content.body, "## Template body");
    }

    #[test]
    fn create_run_creates_requirement_and_links_parents() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();

        let mut directory = Directory::new(root.clone()).expect("failed to load directory");
        let parent = directory
            .add_requirement("SYS", "# Parent".to_string())
            .unwrap();
        directory
            .flush()
            .expect("failed to flush parent requirement");

        let create = Command {
            kind: "USR".to_string(),
            parent: vec![parent.hrid().clone()],
            title: Some("Child".to_string()),
            body: Some("body text".to_string()),
        };

        create
            .run(root.clone(), &mut std::io::sink())
            .expect("create command should succeed");

        let directory = Directory::new(root).expect("failed to load directory");
        let child = find_with_kind(&directory, "USR");

        assert!(
            child
                .parents
                .iter()
                .any(|(_uuid, info)| info.hrid == *parent.hrid())
        );
        assert_eq!(child.content.title, "Child");
        assert_eq!(child.content.body, "body text");
    }
}
