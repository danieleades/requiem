//! The `req graph` command: print the requirements graph as Graphviz DOT.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::PathBuf,
};

use req_core::{Directory, Hrid};
use tracing::instrument;

use super::parse_hrid;

/// Print the requirements graph in Graphviz DOT format
///
/// Arrows point from parents to children. To draw the graph, install Graphviz
/// and run:
///
///   req graph | dot -Tsvg -o graph.svg
#[derive(Debug, clap::Parser)]
#[command(verbatim_doc_comment)]
pub struct Command {
    /// Only include these requirements, their ancestors and their descendants
    #[arg(value_name = "HRID", value_parser = parse_hrid)]
    hrids: Vec<Hrid>,

    /// Leave out the descendants of the given requirements
    #[arg(long, requires = "hrids", conflicts_with = "descendants")]
    ancestors: bool,

    /// Leave out the ancestors of the given requirements
    #[arg(long, requires = "hrids")]
    descendants: bool,
}

impl Command {
    #[instrument(skip(out))]
    pub fn run(self, root: PathBuf, out: &mut impl Write) -> anyhow::Result<()> {
        let directory = Directory::new(root)?;
        let digits = directory.config().digits();
        let quote = |hrid: &Hrid| format!("\"{}\"", hrid.display(digits));

        let mut included = BTreeSet::new();
        for hrid in self.hrids {
            if directory.find_by_hrid(&hrid).is_none() {
                anyhow::bail!("Requirement {} not found", hrid.display(digits));
            }
            if !self.descendants {
                included.extend(directory.ancestors_of(&hrid));
            }
            if !self.ancestors {
                included.extend(directory.descendants_of(&hrid));
            }
            included.insert(hrid);
        }

        let requirements: BTreeMap<_, _> = directory
            .requirements()
            .filter(|requirement| included.is_empty() || included.contains(requirement.hrid))
            .map(|requirement| (requirement.hrid, requirement))
            .collect();

        writeln!(out, "digraph requirements {{")?;
        writeln!(out, "  node [shape=box];")?;
        for (hrid, requirement) in &requirements {
            let title = requirement
                .content
                .title
                .replace('\\', r"\\")
                .replace('"', "\\\"");
            let id = hrid.display(digits);
            writeln!(out, "  {} [label=\"{id}\\n{title}\"];", quote(hrid))?;
        }
        // Missing parents are identified by UUID, because their HRID may have
        // been reused.
        let mut missing = BTreeMap::new();
        for (child, requirement) in &requirements {
            let mut parents = BTreeSet::new();
            for (uuid, stored) in &requirement.parents {
                match directory.find_by_uuid(*uuid) {
                    Some(parent) if requirements.contains_key(parent.hrid) => {
                        parents.insert(quote(parent.hrid));
                    }
                    None if !self.descendants => {
                        missing.insert(*uuid, &stored.hrid);
                        parents.insert(format!("\"{uuid}\""));
                    }
                    _ => {}
                }
            }
            for parent in parents {
                writeln!(out, "  {parent} -> {};", quote(child))?;
            }
        }
        for (uuid, hrid) in missing {
            let id = hrid.display(digits);
            writeln!(out, "  \"{uuid}\" [label=\"{id}\\n(missing)\"];")?;
        }
        writeln!(out, "}}")?;
        Ok(())
    }
}
