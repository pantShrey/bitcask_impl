use crate::{KvError, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    ffi::OsStr,
    fs::{self, File, OpenOptions, create_dir_all, read_dir},
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::PathBuf,
};
const COMPACTION_LIMIT: u64 = 1024 * 1024;
const FILE_LIMIT: u64 = 1024 * 1024;
/// A persistent key-value store.
///
/// `KvStore` maintains a log-structured file system for storage and an in-memory hash map
/// for key indexing. It supports `set`, `get`, and `remove` operations.
///
/// # Examples
///
/// ```rust
/// use kvs::KvStore;
/// use tempfile::TempDir;
///
/// let temp_dir = TempDir::new().unwrap();
/// let mut store = KvStore::open(temp_dir.path()).unwrap();
///
/// store.set("key".to_owned(), "value".to_owned()).unwrap();
/// let val = store.get("key".to_owned()).unwrap();
/// assert_eq!(val, Some("value".to_owned()));
/// ```
pub struct KvStore {
    store: HashMap<String, LogPointer>,
    writer: BufWriterPos<File>,
    readers: HashMap<u64, BufReader<File>>,
    current_generation: u64,
    path: PathBuf,
    stale_bytes: u64,
}
impl KvStore {
    /// Opens a `KvStore` with the given path.
    ///
    /// This will create the directory if it does not exist and load the
    /// existing data into memory.
    ///
    /// # Arguments
    ///
    /// * `path` - A path to a directory where the logs will be stored.
    ///
    /// # Errors
    ///
    /// Propagates I/O errors if the directory cannot be created or files cannot be opened.
    pub fn open(path: impl Into<PathBuf>) -> Result<KvStore> {
        let path = path.into();
        create_dir_all(&path)?;
        let mut store = HashMap::new();
        let mut readers = HashMap::new();
        let mut stale_bytes = 0;
        let log_generations = KvStore::get_logs_sorted(&path)?;
        for &generation in &log_generations {
            let log_path = path.join(format!("{}.log", generation));
            let mut reader = BufReader::new(File::open(&log_path)?);
            stale_bytes += KvStore::load(&mut reader, &mut store, generation)?;
            readers.insert(generation, reader);
        }
        let current_generation = *log_generations.last().unwrap_or(&1);
        let log_path = path.join(format!("{}.log", current_generation));
        let writer = BufWriterPos::new(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)?,
        )?;
        if let std::collections::hash_map::Entry::Vacant(e) = readers.entry(current_generation) {
            let reader = BufReader::new(File::open(&log_path)?);
            e.insert(reader);
        }

        Ok(KvStore {
            store,
            writer,
            readers,
            current_generation,
            path,
            stale_bytes,
        })
    }
    /// Gets the string value of a given string key.
    ///
    /// Returns `None` if the key does not exist.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # use kvs::KvStore;
    /// # use tempfile::TempDir;
    /// # let temp_dir = TempDir::new().unwrap();
    /// # let mut store = KvStore::open(temp_dir.path()).unwrap();
    /// store.set("key".to_owned(), "value".to_owned()).unwrap();
    /// assert_eq!(store.get("key".to_owned()).unwrap(), Some("value".to_owned()));
    /// assert_eq!(store.get("unknown".to_owned()).unwrap(), None);
    /// ```
    pub fn get(&mut self, key: String) -> Result<Option<String>> {
        let log_pointer = match self.store.get(&key) {
            Some(log_ptr) => log_ptr,
            None => return Ok(None),
        };
        let reader = self
            .readers
            .get_mut(&log_pointer.generation)
            .expect("Reader Should Exist");
        reader.seek(std::io::SeekFrom::Start(log_pointer.offset))?;
        let mut stream = serde_json::Deserializer::from_reader(reader).into_iter::<Command>();
        if let Some(result) = stream.next() {
            let cmd = result?;
            match cmd {
                Command::Set { key: _, value } => Ok(Some(value)),
                Command::Rm { key: _ } => Ok(None),
            }
        } else {
            Ok(None)
        }
    }
    /// Sets the value of a string key to a string.
    ///
    /// If the key already exists, the value will be overwritten.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # use kvs::KvStore;
    /// # use tempfile::TempDir;
    /// # let temp_dir = TempDir::new().unwrap();
    /// # let mut store = KvStore::open(temp_dir.path()).unwrap();
    /// store.set("my_key".to_owned(), "my_value".to_owned()).unwrap();
    /// ```
    pub fn set(&mut self, key: String, value: String) -> Result<()> {
        let cmd = Command::Set {
            key: key.clone(),
            value: value.clone(),
        };
        let offset = self.writer.pos;
        serde_json::to_writer(&mut self.writer, &cmd)?;
        self.writer.flush()?;
        let end_pos = self.writer.pos;
        if let Some(old_pointer) = self
            .store
            .insert(key, (self.current_generation, (offset..end_pos)).into())
        {
            self.stale_bytes += old_pointer.len;
        };

        if self.stale_bytes > COMPACTION_LIMIT {
            self.compact()?;
        } else if end_pos > FILE_LIMIT {
            self.create_new_log()?;
        }

        Ok(())
    }
    /// Removes a given key.
    ///
    /// # Errors
    ///
    /// Returns `KvError::KeyNotFound` if the key does not exist.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # use kvs::KvStore;
    /// # use tempfile::TempDir;
    /// # let temp_dir = TempDir::new().unwrap();
    /// # let mut store = KvStore::open(temp_dir.path()).unwrap();
    /// store.set("key".to_owned(), "value".to_owned()).unwrap();
    /// store.remove("key".to_owned()).unwrap();
    /// ```
    pub fn remove(&mut self, key: String) -> Result<()> {
        let cmd = Command::Rm { key: key.clone() };
        if self.store.contains_key(&key) {
            let init_pos = self.writer.pos;
            serde_json::to_writer(&mut self.writer, &cmd)?;
            self.writer.flush()?;
            let end_pos = self.writer.pos;
            if let Some(old_pointer) = self.store.remove(&key) {
                self.stale_bytes += old_pointer.len + end_pos - init_pos;
            }
            Ok(())
        } else {
            Err(KvError::KeyNotFound)
        }
    }
}

impl KvStore {
    fn get_logs_sorted(path: &PathBuf) -> Result<Vec<u64>> {
        let mut logs: Vec<u64> = read_dir(path)?
            .flat_map(|res| -> Result<PathBuf> { Ok(res?.path()) })
            .filter(|file| file.is_file() && file.extension() == Some("log".as_ref()))
            .flat_map(|file| {
                file.file_name()
                    .and_then(OsStr::to_str)
                    .map(|s| s.trim_end_matches(".log"))
                    .map(str::parse::<u64>)
            })
            .flatten()
            .collect();
        logs.sort_unstable(); //less memory
        Ok(logs)
    }

    fn load(
        reader: &mut BufReader<File>,
        store: &mut HashMap<String, LogPointer>,
        generation: u64,
    ) -> Result<u64> {
        let mut stale_bytes: u64 = 0;
        let mut pos: u64 = reader.seek(SeekFrom::Start(0))?;

        let mut stream = serde_json::Deserializer::from_reader(reader).into_iter::<Command>();
        while let Some(json) = stream.next() {
            let cmd = json?;
            let offset = stream.byte_offset() as u64;
            match cmd {
                Command::Set { key, .. } => {
                    if let Some(stale_pointer) = store.insert(key, (generation, pos..offset).into())
                    {
                        stale_bytes += stale_pointer.len;
                    }
                }
                Command::Rm { key } => {
                    if let Some(stale_pointer) = store.remove(&key) {
                        stale_bytes += stale_pointer.len;
                    }
                    stale_bytes += offset - pos; //remove itself is stale
                }
            }

            pos = offset;
        }

        Ok(stale_bytes)
    }

    fn create_new_log(&mut self) -> Result<()> {
        self.current_generation += 1;
        let log_path = self.path.join(format!("{}.log", self.current_generation));
        self.writer = BufWriterPos::new(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)?,
        )?;
        self.readers.insert(
            self.current_generation,
            BufReader::new(File::open(&log_path)?),
        );
        Ok(())
    }
    //write everything new copy data and delete all the old
    fn compact(&mut self) -> Result<()> {
        let compaction_gen = self.current_generation + 1;
        let log_path = self.path.join(format!("{}.log", compaction_gen));
        let mut compaction_writer = BufWriterPos::new(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)?,
        )?;

        for old_pointer in self.store.values_mut() {
            let reader = self
                .readers
                .get_mut(&old_pointer.generation)
                .expect("Should exist");
            reader.seek(SeekFrom::Start(old_pointer.offset))?;
            let mut entry_reader = reader.take(old_pointer.len);

            old_pointer.offset = compaction_writer.pos;
            old_pointer.generation = compaction_gen;

            io::copy(&mut entry_reader, &mut compaction_writer)?;
        }
        compaction_writer.flush()?;

        let old_gens: Vec<u64> = self
            .readers
            .keys()
            .filter(|&&key| key < compaction_gen)
            .cloned()
            .collect();

        for old_gen in old_gens {
            let log_path = self.path.join(format!("{}.log", old_gen));
            self.readers.remove(&old_gen);
            fs::remove_file(&log_path)?;
        }

        self.current_generation = compaction_gen;
        self.writer = compaction_writer;
        self.readers
            .insert(compaction_gen, BufReader::new(File::open(&log_path)?));
        self.stale_bytes = 0;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
enum Command {
    Set { key: String, value: String },

    Rm { key: String },
}

struct LogPointer {
    generation: u64,
    offset: u64,
    len: u64, //helps in compaction
}
impl From<(u64, Range<u64>)> for LogPointer {
    fn from((generation, range): (u64, Range<u64>)) -> Self {
        LogPointer {
            generation,
            offset: range.start,
            len: range.end - range.start,
        }
    }
}
//Faster Writes and Compaction without relying on stream_position to know position
struct BufWriterPos<W: Write + Seek> {
    writer: BufWriter<W>,
    pos: u64,
}
impl<W: Write + Seek> BufWriterPos<W> {
    fn new(mut inner: W) -> Result<Self> {
        let pos = inner.seek(SeekFrom::End(0))?;
        Ok(BufWriterPos {
            writer: BufWriter::new(inner),
            pos,
        })
    }
}

impl<W: Write + Seek> Write for BufWriterPos<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = self.writer.write(buf)?;
        self.pos += len as u64;
        Ok(len)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

impl<W: Write + Seek> Seek for BufWriterPos<W> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.pos = self.writer.seek(pos)?;
        Ok(self.pos)
    }
}
