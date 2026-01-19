//! # kvs
//!
//! `kvs` is a simple key-value store implementation in Rust.
//! It uses a log-structured file storage system (Bitcask).
//!
//! ## Usage
//!
//! ```rust
//! use kvs::KvStore;
//!
//! # use tempfile::TempDir;
//! # let temp_dir = TempDir::new().unwrap();
//! // Open a KvStore at a given path.
//! // Here we use a temporary directory, but you can use "./db" etc.
//! let mut store = KvStore::open(temp_dir.path()).unwrap();
//!
//! store.set("key".to_owned(), "value".to_owned()).unwrap();
//! let val = store.get("key".to_owned()).unwrap();
//!
//! assert_eq!(val, Some("value".to_owned()));
//! ```
pub use error::{KvError, Result};
pub use kv::KvStore;

mod error;
mod kv;
