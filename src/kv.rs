use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{File, OpenOptions, create_dir_all},
    io::{BufReader, BufWriter, Write},
    path::PathBuf,
};
use thiserror::Error;

pub struct KvStore {
    store: HashMap<String, String>,
    writer: BufWriter<File>,
}
impl KvStore {
    pub fn open(path: impl Into<PathBuf>) -> Result<KvStore> {
        let path = path.into();
        create_dir_all(&path)?;
        let kvpath = &path.join("kvs.log");
        let writer = BufWriter::new(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(kvpath)?,
        );
        let reader = BufReader::new(File::open(kvpath)?);
        let stream = serde_json::Deserializer::from_reader(reader).into_iter::<Command>();
        let mut store: HashMap<String, String> = HashMap::new();
        for json in stream {
            let command = json?;

            match command {
                Command::Set { key, value } => {
                    store.insert(key, value);
                }
                Command::Rm { key } => {
                    store.remove(&key);
                }
            }
        }
        Ok(KvStore {
             store,
             writer,
        })
    }
    pub fn get(&self, key: String) -> Result<Option<String>> {
        if self.store.contains_key(&key) {
            Ok(self.store.get(&key).cloned())
        } else {
            Ok(None)
        }
    }
    pub fn set(&mut self, key: String, value: String) -> Result<()> {
        let cmd = Command::Set {
            key: key.clone(),
            value: value.clone(),
        };
        serde_json::to_writer(&mut self.writer, &cmd)?;
        self.writer.flush()?;
        self.store.insert(key, value);
        Ok(())
    }
    pub fn remove(&mut self, key: String) -> Result<()> {
        let cmd = Command::Rm { key: key.clone() };
        if self.store.contains_key(&key) {
            serde_json::to_writer(&mut self.writer, &cmd)?;
            self.writer.flush()?;
            self.store.remove(&key);
            Ok(())
        } else {
            Err(KvError::KeyNotFound)
        }
    }
}
pub type Result<T> = std::result::Result<T, KvError>;
#[derive(Debug, Error)]
pub enum KvError {
    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Serde(#[from] serde_json::Error),

    #[error("key not found")]
    KeyNotFound,

    #[error("unexpected command type")]
    UnexpectedCommandType,
}
#[derive(Serialize, Deserialize)]
enum Command {
    Set { key: String, value: String },

    Rm { key: String },
}
