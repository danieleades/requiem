//! Human-readable identifiers (HRIDs): parsing, validation, and display.

use std::{fmt, num::NonZeroUsize, ops::Deref, str::FromStr};

use non_empty_string::NonEmptyString;

/// A validated namespace segment (allows lowercase/mixed-case alphabetic).
///
/// Used for HRID namespace segments to allow human-friendly names like `auth`,
/// `api`, etc. while keeping kinds (e.g., `USR`, `SYS`) uppercase.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NamespaceSegment(String);

impl NamespaceSegment {
    /// Creates a new `NamespaceSegment` from a string.
    ///
    /// # Errors
    ///
    /// Returns an error if the string is empty or contains
    /// characters other than alphabetic letters (a-z, A-Z).
    pub fn new(s: String) -> Result<Self, String> {
        if s.is_empty() || !s.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(
                "namespace segment must be non-empty and contain only letters (a-z, A-Z)"
                    .to_string(),
            );
        }
        Ok(Self(s))
    }

    /// Returns the string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for NamespaceSegment {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for NamespaceSegment {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value.to_string())
    }
}

impl AsRef<str> for NamespaceSegment {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Deref for NamespaceSegment {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::Display for NamespaceSegment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for NamespaceSegment {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s.to_string())
    }
}

/// A validated string containing only uppercase alphabetic characters ([A-Z]+).
///
/// Used for HRID kinds (e.g., `USR`, `SYS`) to ensure they conform to the
/// required uppercase format.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct KindString(NonEmptyString);

impl KindString {
    /// Creates a new `KindString` from a string.
    ///
    /// # Errors
    ///
    /// Returns `InvalidKindError` if the string is empty or contains
    /// characters other than uppercase letters (A-Z).
    pub fn new(s: String) -> Result<Self, InvalidKindError> {
        // Check non-empty
        let non_empty = NonEmptyString::new(s.clone()).map_err(|_| InvalidKindError(s.clone()))?;

        // Check all characters are uppercase ASCII letters
        if !s.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(InvalidKindError(s));
        }

        Ok(Self(non_empty))
    }

    /// Returns the string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<String> for KindString {
    type Error = InvalidKindError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for KindString {
    type Error = InvalidKindError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value.to_string())
    }
}

impl AsRef<str> for KindString {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl Deref for KindString {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.0.as_str()
    }
}

impl fmt::Display for KindString {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for KindString {
    type Err = InvalidKindError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s.to_string())
    }
}

/// Error returned when a string doesn't match the required pattern [A-Z]+.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("Invalid kind string '{0}': must be non-empty and contain only uppercase letters (A-Z)")]
pub struct InvalidKindError(String);

/// A human-readable identifier (HRID) for a requirement.
///
/// Format:
/// `{NAMESPACE*}-{KIND}-{ID}`, where:
/// - `NAMESPACE` is an optional sequence of alphabetic segments with lowercase
///   support (e.g. `component-subcomponent`, `auth-api`)
/// - `KIND` is an uppercase alphabetic category string (e.g. `USR`, `SYS`)
/// - `ID` is a positive non-zero integer (e.g. `001`, `123`)
///
/// Examples: `USR-001`, `SYS-099`, `auth-api-SYS-005`
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hrid {
    namespace: Vec<NamespaceSegment>,
    kind: KindString,
    id: NonZeroUsize,
}

impl Hrid {
    /// Create an HRID with no namespace.
    ///
    /// This is an infallible constructor that takes pre-validated types.
    #[must_use]
    pub const fn new(kind: KindString, id: NonZeroUsize) -> Self {
        Self::new_with_namespace(Vec::new(), kind, id)
    }

    /// Create an HRID with the given namespace.
    ///
    /// This is an infallible constructor that takes pre-validated types.
    #[must_use]
    pub const fn new_with_namespace(
        namespace: Vec<NamespaceSegment>,
        kind: KindString,
        id: NonZeroUsize,
    ) -> Self {
        Self {
            namespace,
            kind,
            id,
        }
    }

    /// Parses an HRID, normalizing the KIND segment to uppercase.
    ///
    /// This is a convenience for user-facing boundaries (CLI arguments, tool
    /// parameters): `auth-sys-001` parses as `auth-SYS-001`. Namespace case
    /// is preserved.
    ///
    /// # Errors
    ///
    /// Returns an error if the string is not a valid HRID.
    pub fn parse_lenient(s: &str) -> Result<Self, Error> {
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() < 2 {
            return Err(Error::Syntax(s.to_string()));
        }

        // Uppercase only the KIND segment (second-to-last position).
        let kind_index = parts.len() - 2;
        let normalized = parts
            .iter()
            .enumerate()
            .map(|(i, part)| {
                if i == kind_index {
                    part.to_uppercase()
                } else {
                    (*part).to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("-");

        normalized.parse()
    }

    /// Returns the namespace segments as strings.
    pub fn namespace(&self) -> Vec<&str> {
        self.namespace
            .iter()
            .map(NamespaceSegment::as_str)
            .collect()
    }

    /// Returns the kind component as a string.
    #[must_use]
    pub fn kind(&self) -> &str {
        self.kind.as_str()
    }

    /// Returns the numeric ID component.
    #[must_use]
    pub const fn id(&self) -> NonZeroUsize {
        self.id
    }

    /// Returns the prefix (namespace + kind) without the numeric ID.
    ///
    /// For example:
    /// - "USR" for a requirement with no namespace and kind "USR"
    /// - "AUTH-USR" for a requirement with namespace `["AUTH"]` and kind "USR"
    #[must_use]
    pub fn prefix(&self) -> String {
        if self.namespace.is_empty() {
            self.kind.to_string()
        } else {
            let namespace_str = self
                .namespace
                .iter()
                .map(NamespaceSegment::as_str)
                .collect::<Vec<_>>()
                .join("-");
            format!("{}-{}", namespace_str, self.kind)
        }
    }

    /// Returns a displayable representation with the specified digit width.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::num::NonZeroUsize;
    ///
    /// use requiem_core::{Hrid, domain::hrid::KindString};
    ///
    /// let kind = KindString::new("USR".to_string()).unwrap();
    /// let id = NonZeroUsize::new(42).unwrap();
    /// let hrid = Hrid::new(kind, id);
    ///
    /// assert_eq!(hrid.display(3).to_string(), "USR-042");
    /// assert_eq!(hrid.display(4).to_string(), "USR-0042");
    /// assert_eq!(hrid.display(2).to_string(), "USR-42");
    /// ```
    #[must_use]
    pub const fn display(&self, digits: usize) -> FormattedHrid<'_> {
        FormattedHrid { hrid: self, digits }
    }
}

/// A wrapper type that formats an HRID with a specified digit width.
///
/// This type is returned by [`Hrid::display`] and implements [`fmt::Display`]
/// to format the HRID with the configured number of digits.
#[derive(Debug, Clone, Copy)]
pub struct FormattedHrid<'a> {
    hrid: &'a Hrid,
    digits: usize,
}

impl fmt::Display for FormattedHrid<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let id_str = format!("{:0width$}", self.hrid.id, width = self.digits);
        if self.hrid.namespace.is_empty() {
            write!(f, "{}-{}", self.hrid.kind, id_str)
        } else {
            let namespace_str = self
                .hrid
                .namespace
                .iter()
                .map(NamespaceSegment::as_str)
                .collect::<Vec<_>>()
                .join("-");
            write!(f, "{}-{}-{}", namespace_str, self.hrid.kind, id_str)
        }
    }
}

/// Errors that can occur during HRID parsing or construction.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// Invalid HRID format (malformed structure).
    #[error("Invalid HRID format: {0}")]
    Syntax(String),

    /// Invalid ID value in HRID (non-numeric or zero).
    #[error("Invalid ID in HRID '{0}': expected a non-zero integer, got {1}")]
    Id(String, String),

    /// ID cannot be zero.
    #[error("Invalid ID: cannot be zero")]
    ZeroId,

    /// Invalid kind string (not uppercase alphabetic).
    #[error(transparent)]
    Kind(InvalidKindError),

    /// Invalid namespace segment.
    #[error("Invalid namespace segment in HRID '{0}': {1}")]
    Namespace(String, String),
}

impl From<InvalidKindError> for Error {
    fn from(err: InvalidKindError) -> Self {
        Self::Kind(err)
    }
}

impl FromStr for Hrid {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Early validation: check for empty string or malformed structure
        if s.is_empty()
            || s.starts_with('-')
            || s.ends_with('-')
            || s.contains("--")
            || !s.contains('-')
        {
            return Err(Error::Syntax(s.to_string()));
        }

        let parts: Vec<&str> = s.split('-').collect();

        // Must have at least KIND-ID (2 parts)
        if parts.len() < 2 {
            return Err(Error::Syntax(s.to_string()));
        }

        // Parse ID from the last part
        let id_str = parts[parts.len() - 1];
        let id_usize = id_str
            .parse::<usize>()
            .map_err(|_| Error::Id(s.to_string(), id_str.to_string()))?;
        let id = NonZeroUsize::new(id_usize)
            .ok_or_else(|| Error::Id(s.to_string(), id_str.to_string()))?;

        // Parse KIND from the second-to-last part
        let kind_str = parts[parts.len() - 2];
        let kind = KindString::new(kind_str.to_string())?;

        // Parse namespace from all remaining parts
        let namespace = if parts.len() > 2 {
            parts[..parts.len() - 2]
                .iter()
                .map(|&segment| NamespaceSegment::new(segment.to_string()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| Error::Namespace(s.to_string(), e))?
        } else {
            Vec::new()
        };

        Ok(Self::new_with_namespace(namespace, kind, id))
    }
}

impl TryFrom<&str> for Hrid {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

#[cfg(test)]
mod tests {
    use test_case::test_case;

    use super::*;

    #[test_case("URS-001", &[], "URS", 1; "no namespace")]
    #[test_case("SYS-1000", &[], "SYS", 1000; "more than three digits")]
    #[test_case("COMPONENT-SYS-005", &["COMPONENT"], "SYS", 5; "one namespace")]
    #[test_case("A-B-C-REQ-123", &["A", "B", "C"], "REQ", 123; "nested namespaces")]
    #[test_case("Auth-api-SYS-001", &["Auth", "api"], "SYS", 1; "namespaces keep their case")]
    fn parses_and_displays(input: &str, namespace: &[&str], kind: &str, id: usize) {
        let hrid = Hrid::from_str(input).unwrap();
        assert_eq!(hrid.namespace(), namespace);
        assert_eq!(hrid.kind(), kind);
        assert_eq!(hrid.id().get(), id);
        assert_eq!(hrid.display(3).to_string(), input);
        assert_eq!(Hrid::try_from(input).unwrap(), hrid);
    }

    #[test]
    fn leading_zeros_are_optional() {
        assert_eq!(Hrid::from_str("NS-SYS-42"), Hrid::from_str("NS-SYS-042"));
    }

    #[test_case(""; "empty")]
    #[test_case("-"; "only a dash")]
    #[test_case("URS001"; "no dash")]
    #[test_case("-001"; "empty kind")]
    #[test_case("URS--1"; "negative id")]
    #[test_case("-NS-SYS-001"; "empty first namespace")]
    #[test_case("NS--SYS-001"; "empty inner namespace")]
    fn rejects_bad_structure(input: &str) {
        assert_eq!(Hrid::from_str(input), Err(Error::Syntax(input.to_string())));
    }

    #[test_case("URS-abc", "abc"; "letters")]
    #[test_case("NS-URS-abc", "abc"; "letters after namespace")]
    #[test_case("SYS-12abc", "12abc"; "mixed")]
    #[test_case("URS-0", "0"; "zero")]
    fn rejects_bad_id(input: &str, id: &str) {
        let expected = Error::Id(input.to_string(), id.to_string());
        assert_eq!(Hrid::from_str(input), Err(expected));
    }

    #[test_case("urs-001"; "no namespace")]
    #[test_case("auth-sys-001"; "after namespace")]
    fn rejects_lowercase_kind(input: &str) {
        assert!(matches!(Hrid::from_str(input), Err(Error::Kind(_))));
    }

    #[test_case(""; "empty")]
    #[test_case("sys"; "lowercase")]
    fn kind_string_rejects(kind: &str) {
        assert!(KindString::new(kind.to_string()).is_err());
    }

    #[test]
    fn parse_lenient_normalizes_kind_only() {
        // The KIND segment is normalized to uppercase; namespaces keep their
        // case; already-uppercase input is untouched.
        for (input, expected) in [
            ("SYSTEM-AUTH-REQ-001", "SYSTEM-AUTH-REQ-001"),
            ("auth-SyS-001", "auth-SYS-001"),
            ("Auth-Api-SYS-001", "Auth-Api-SYS-001"),
            ("req-001", "REQ-001"),
            ("a-b-c-d-sys-001", "a-b-c-d-SYS-001"),
        ] {
            let hrid = Hrid::parse_lenient(input).unwrap();
            assert_eq!(hrid.display(3).to_string(), expected, "input: {input}");
        }
    }

    #[test]
    fn parse_lenient_rejects_invalid_input() {
        for input in ["invalid", "auth-SYS-invalid", "auth-SYS-000", ""] {
            assert!(Hrid::parse_lenient(input).is_err(), "input: {input}");
        }
    }

    #[test_case(2, "SYS-1", "SYS-01"; "two digits")]
    #[test_case(2, "SYS-99", "SYS-99"; "largest id that fits")]
    #[test_case(2, "SYS-100", "SYS-100"; "one digit too long")]
    #[test_case(3, "SYS-12345", "SYS-12345"; "two digits too long")]
    #[test_case(5, "A-B-SYS-42", "A-B-SYS-00042"; "five digits with namespaces")]
    fn display_pads_ids(digits: usize, input: &str, expected: &str) {
        let hrid = Hrid::from_str(input).unwrap();
        assert_eq!(hrid.display(digits).to_string(), expected);
    }

    #[test]
    fn every_part_counts_for_equality() {
        let hrid = Hrid::from_str("URS-042").unwrap();
        for other in ["SYS-042", "URS-043", "ns-URS-042"] {
            assert_ne!(hrid, Hrid::from_str(other).unwrap(), "{other}");
        }
    }

    #[test]
    fn errors_describe_the_problem() {
        for (input, expected) in [
            ("URS001", "Invalid HRID format: URS001"),
            (
                "URS-bad",
                "Invalid ID in HRID 'URS-bad': expected a non-zero integer, got bad",
            ),
        ] {
            assert_eq!(Hrid::from_str(input).unwrap_err().to_string(), expected);
        }
    }
}
