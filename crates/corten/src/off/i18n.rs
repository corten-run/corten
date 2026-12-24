//! Dates and zones as data, in a build without pages: no messages, no locale formats.

#[path = "i18n_format.rs"]
mod format;
#[path = "../i18n/local.rs"]
mod local;
#[path = "../i18n/visitor.rs"]
mod visitor;

#[cfg(feature = "log")]
pub(crate) use format::civil_from_days;
pub use format::{parse_timestamp, Day, InvalidDay, Offset, Utc, Weekday, Zone};
pub use local::{InvalidLocalDateTime, InvalidTimeOfDay, LocalDateTime, TimeOfDay};
#[cfg(feature = "zones")]
pub use visitor::Visitor;
pub(crate) use visitor::Scope;
#[cfg(feature = "zones")]
pub(crate) use visitor::ZoneScope;
