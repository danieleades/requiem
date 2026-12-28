//! The [`Outline`] of a requirement: everything except its body.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use borsh::{BorshDeserialize, BorshSerialize};
use jiff::Timestamp;
use uuid::Uuid;

use crate::domain::Hrid;

/// What a [`Directory`](crate::Directory) holds about a requirement: everything
/// that is needed to answer questions about the whole set, but not the body.
#[derive(Debug, Clone, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub struct Outline {
    /// Globally unique, perpetually stable identifier.
    pub uuid: Uuid,
    /// Globally unique, human-readable identifier. This can change.
    pub hrid: Hrid,
    /// Title of the requirement (without HRID or markdown heading markers).
    pub title: String,
    /// Tags associated with the requirement.
    pub tags: BTreeSet<String>,
    /// When the requirement was created.
    #[borsh(
        serialize_with = "write_timestamp",
        deserialize_with = "read_timestamp"
    )]
    pub created: Timestamp,
    /// A hash of the body and tags, which stands in for the body.
    pub fingerprint: String,
    /// The links to parents, as stored in this requirement.
    ///
    /// The HRIDs can be out of date.
    /// [`Directory::parents`](crate::Directory::parents) returns the current
    /// ones.
    pub parents: BTreeMap<Uuid, Parent>,
}

/// A link to a parent, as stored in the child.
#[derive(Debug, Clone, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub struct Parent {
    /// The parent's HRID when the link was last updated.
    pub hrid: Hrid,
    /// The parent's fingerprint when the link was last reviewed.
    pub fingerprint: String,
}

fn write_timestamp<W: io::Write>(timestamp: &Timestamp, writer: &mut W) -> io::Result<()> {
    timestamp.as_nanosecond().serialize(writer)
}

fn read_timestamp<R: io::Read>(reader: &mut R) -> io::Result<Timestamp> {
    Timestamp::from_nanosecond(i128::deserialize_reader(reader)?).map_err(io::Error::other)
}
