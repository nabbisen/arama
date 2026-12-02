// Cross-namespace, session-persistence, parallel-reader, and
// directory-summary integration tests for arama-cache.

#[path = "helpers.rs"]
#[allow(dead_code)]
mod helpers;

#[path = "cross/delete_and_list.rs"]
mod delete_and_list;
#[path = "cross/dir_clear.rs"]
mod dir_clear;
#[path = "cross/dir_summary.rs"]
mod dir_summary;
#[path = "cross/parallel.rs"]
mod parallel;
#[path = "cross/persistence.rs"]
mod persistence;
#[path = "cross/shared_reader.rs"]
mod shared_reader;
