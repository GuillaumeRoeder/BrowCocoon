//! Cœur métier de BrowCocoon, porté depuis `cocoon/core/` de WorldCocoon.
//! Aucun accès UI ici : ce module est testable avec `cargo test`.

pub mod ai;
pub mod backup;
pub mod crypto;
pub mod exporters;
pub mod project;
pub mod recents;
pub mod search;
pub mod spell;
pub mod stats;
pub mod storage;
