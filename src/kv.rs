use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{File, OpenOptions, create_dir_all},
    io::{BufReader, BufWriter, Seek, Write},
    path::PathBuf,
};
use thiserror::Error;

pub struct KvStore {
    store: HashMap<String, u64>,
    writer: BufWriter<File>,
    reader: BufReader<File>
}
impl KvStore {
    pub fn open(path: impl Into<PathBuf>) -> Result<KvStore> {
        let path = path.into();
        create_dir_all(&path)?;
        let kvpath = &path.join("kvs.log");
        let mut writer = BufWriter::new(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(kvpath)?,
        );
        writer.seek(std::io::SeekFrom::End(0))?;
        let reader = BufReader::new(File::open(kvpath)?);
        let mut stream = serde_json::Deserializer::from_reader(reader).into_iter::<Command>();
        let mut store: HashMap<String, u64> = HashMap::new();
        let mut pos = stream.byte_offset();
        while let Some(res) = stream.next(){
            let command = res?;
            match command {
                Command::Set { key, value: _} => {
                    store.insert(key, pos as u64);
                }
                Command::Rm { key } => {
                    store.remove(&key);
                }
            }
            pos = stream.byte_offset();
        }
        Ok(KvStore {
             store,
             writer,
             reader: BufReader::new(File::open(kvpath)?)
        })
    }
    pub fn get(&mut self, key: String) -> Result<Option<String>> {

        
        let offset = match self.store.get(&key) {
            Some(pos) => *pos,
            None => return Ok(None),
        };
            self.reader.seek(std::io::SeekFrom::Start(offset))?;
            let mut stream = serde_json::Deserializer::from_reader(&mut self.reader).into_iter::<Command>();
            if let Some(result) = stream.next(){
            let cmd  = result?;
            match cmd {
                Command::Set { key:_, value }=> {
                    Ok(Some(value))
                }
                Command::Rm { key:_ }=>{
                    Ok(None)
                }
            }
        } else {
            Ok(None)
        }
            
        
    }
    pub fn set(&mut self, key: String, value: String) -> Result<()> {
        let cmd = Command::Set {
            key: key.clone(),
            value: value.clone(),
        };
        let offset = self.writer.stream_position()?;
        serde_json::to_writer(&mut self.writer, &cmd)?;
        self.writer.flush()?;
        self.store.insert(key, offset);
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
