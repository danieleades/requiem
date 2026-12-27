//! The `req graph` command: print the requirements graph as Graphviz DOT.

use std::{
    collections::{BTreeMap, BTreeSet},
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
}

impl Command {
    #[instrument]
    pub fn run(self, root: PathBuf) -> anyhow::Result<()> {
        let directory = Directory::new(root)?;
        let digits = directory.config().digits();
        let quote = |hrid: &Hrid| format!("\"{}\"", hrid.display(digits));

        let mut included = BTreeSet::new();
        for hrid in self.hrids {
            if directory.find_by_hrid(&hrid).is_none() {
                anyhow::bail!("Requirement {} not found", hrid.display(digits));
            }
            included.extend(directory.ancestors_of(&hrid));
            included.extend(directory.descendants_of(&hrid));
            included.insert(hrid);
        }

        let requirements: BTreeMap<_, _> = directory
            .requirements()
            .filter(|requirement| included.is_empty() || included.contains(requirement.hrid))
            .map(|requirement| (requirement.hrid, requirement))
            .collect();

        println!("digraph requirements {{");
        println!("  node [shape=box];");
        for (hrid, requirement) in &requirements {
            let title = requirement.title.replace('\\', r"\\").replace('"', "\\\"");
            let id = hrid.display(digits);
            println!("  {} [label=\"{id}\\n{title}\"];", quote(hrid));
        }
        for (child, requirement) in &requirements {
            let parents: BTreeSet<&Hrid> = requirement
                .parents
                .iter()
                .filter_map(|(uuid, stored)| match directory.find_by_uuid(*uuid) {
                    Some(parent) => requirements
                        .contains_key(parent.hrid)
                        .then_some(parent.hrid),
                    None => Some(&stored.hrid),
                })
                .collect();
            for parent in parents {
                println!("  {} -> {};", quote(parent), quote(child));
            }
        }
        println!("}}");
        Ok(())
    }
}
