use std::{collections::HashMap, path::PathBuf};

pub struct KvStore {
    store: HashMap<String, String>,
}
impl Default for KvStore {
    fn default() -> Self {
        Self::new()
    }
}
impl KvStore {
    pub fn new() -> KvStore {
        KvStore {
            store: HashMap::new(),
        }
    }
    pub fn open(path: impl Into<PathBuf> ) -> Result<KvStore>
    {panic!()}
    pub fn get(&self, key: String) -> Result<Option<String>> {
    panic!()}
    pub fn set(&mut self, key: String, value: String)-> Result<()> {
    panic!()}
    pub fn remove(&mut self, key: String) -> Result<()> {
    panic!()}
}
pub type Result<T> = std::result::Result<T,KvError>;
#[derive(Debug)]
pub enum KvError
{}