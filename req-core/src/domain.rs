//! Domain models for requirements management.
//!
//! This module contains the core domain types including requirements,
//! human-readable identifiers (HRIDs), and configuration.

pub mod outline;
pub use outline::{Outline, Parent};

pub mod requirement;
pub use requirement::Requirement;

pub mod config;
pub use config::{Config, InvalidDigits, KindMetadata};

pub mod hrid;
pub use hrid::{Error as HridError, FormattedHrid, Hrid};

pub mod tree;
pub use tree::{
    AcceptLinkError, CycleError, LinkRequirementError, ParentLink, RemoveRequirementError,
    RenameError, SuspectLink, Tree, TreeInsertError, UnlinkRequirementError,
};
