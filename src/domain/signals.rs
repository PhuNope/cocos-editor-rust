//! Typed persistent events. Old serialized rows exist only in offline migration.
/// EV1 standalone typed event persistence DTO (not native scene integration).
pub mod serializable_event;
pub mod callable_catalog;
pub mod event_authoring;
pub mod event_usage;

pub mod event_migration;
pub mod native_event_migration;

pub mod legacy_offline;
pub mod retired_admission;
pub mod event_profile;
