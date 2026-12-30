use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::PathBuf,
    sync::{
        Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Debug)]
pub struct Size {
    pub bytes: u64,
    pub files: u64,
    pub errors: u64,
    pub links: u64,
}
impl Size {
    pub fn add(&mut self, s: Size) {
        self.bytes = self.bytes.saturating_add(s.bytes);
        self.files += s.files;
        self.errors += s.errors;
        self.links += s.links;
    }
    fn file(bytes: u64) -> Self {
        Size {
            bytes,
            files: 1,
            ..Size::default()
        }
    }
}

// Never descend through junctions or symlinks. A cloud placeholder can also
// carry REPARSE_POINT, so skip it explicitly rather than hydrate any content.
fn kind(m: &fs::Metadata) -> char {
    if m.file_attributes() & 0x400 != 0 {
        'L'
    } else if m.is_dir() {
        'D'
    } else {
        'F'
    }
}

fn walk(root: PathBuf, mut report: impl FnMut(Size) -> bool) -> Size {
    let mut stack = vec![root];
    let mut s = Size::default();
    let mut next = Instant::now() + Duration::from_millis(150);
    while let Some(path) = stack.pop() {
        if Instant::now() >= next {
            if !report(s) {
                break;
            }
            next = Instant::now() + Duration::from_millis(150);
        }
        let Ok(entries) = fs::read_dir(path) else {
            s.errors += 1;
            continue;
        };
        for entry in entries {
            let Ok(e) = entry else {
                s.errors += 1;
                continue;
            };
            let Ok(m) = e.metadata() else {
                s.errors += 1;
                continue;
            };
            match kind(&m) {
                'L' => s.links += 1,
                'D' => stack.push(e.path()),
                _ => s.add(Size::file(m.len())),
            }
            if s.files.is_multiple_of(512) && Instant::now() >= next {
                if !report(s) {
                    return s;
                }
                next = Instant::now() + Duration::from_millis(150);
            }
        }
    }
    s
}

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub tag: char,
    pub size: Size,
    pub done: bool,
    pub time: u64,
    pub created: u64,
}
pub enum Event {
    Add(Vec<Entry>),
    Update(usize, Size, bool),
    Done(u64),
    Fail(String),
}
pub fn start(root: PathBuf) -> Receiver<Event> {
    let (tx, rx) = mpsc::sync_channel(64);
    thread::spawn(move || scan(root, tx));
    rx
}

fn scan(root: PathBuf, tx: SyncSender<Event>) {
    let rows = match fs::read_dir(&root) {
        Ok(v) => v,
        Err(e) => {
            let _ = tx.send(Event::Fail(e.to_string()));
            return;
        }
    };
    let mut skipped = 0;
    let mut batch = vec![];
    let mut dirs = vec![];
    let mut last = Instant::now();
    let mut id = 0;
    for item in rows {
        let Ok(e) = item else {
            skipped += 1;
            continue;
        };
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let mut size = Size::default();
        let mut time = 0;
        let mut created = 0;
        let tag = match e.metadata() {
            Ok(m) => {
                time = m.last_write_time();
                created = m.creation_time();
                let tag = kind(&m);
                match tag {
                    'D' => dirs.push((id, path.clone())),
                    'F' => size = Size::file(m.len()),
                    'L' => size.links = 1,
                    _ => (),
                }
                tag
            }
            Err(_) => {
                size.errors = 1;
                'X'
            }
        };
        batch.push(Entry {
            path,
            name,
            tag,
            size,
            time,
            created,
            done: tag != 'D',
        });
        id += 1;
        if batch.len() >= 512 || last.elapsed() > Duration::from_millis(80) {
            if tx.send(Event::Add(std::mem::take(&mut batch))).is_err() {
                return;
            }
            last = Instant::now();
        }
    }
    if !batch.is_empty() && tx.send(Event::Add(batch)).is_err() {
        return;
    }
    let workers = dirs.len().min(4);
    dirs.reverse();
    let queue = Mutex::new(dirs);
    thread::scope(|scope| {
        for _ in 0..workers {
            let q = &queue;
            let send = tx.clone();
            scope.spawn(move || {
                loop {
                    let Some((id, dir)) = q.lock().unwrap().pop() else {
                        break;
                    };
                    let size = walk(dir, |s| send.send(Event::Update(id, s, false)).is_ok());
                    if send.send(Event::Update(id, size, true)).is_err() {
                        break;
                    }
                }
            });
        }
    });
    let _ = tx.send(Event::Done(skipped));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_and_empty() {
        let root = std::env::current_dir()
            .unwrap()
            .join(format!("test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join("данные/dir")).unwrap();
        fs::create_dir(root.join("empty")).unwrap();
        fs::write(root.join("данные/dir/1"), [1u8; 1234]).unwrap();
        fs::write(root.join("данные/2"), [1u8; 66]).unwrap();
        fs::write(root.join("файл.txt"), [1u8; 30]).unwrap();
        let mut entries = vec![];
        let mut done = false;
        for msg in start(root.clone()) {
            match msg {
                Event::Add(items) => entries.extend(items),
                Event::Update(id, size, true) => {
                    entries[id].size = size;
                    entries[id].done = true;
                }
                Event::Done(0) => done = true,
                Event::Fail(e) => panic!("{e}"),
                _ => (),
            }
        }
        assert!(done && entries.iter().all(|e| e.done));
        assert_eq!(entries.len(), 3);
        let find = |name: &str| entries.iter().find(|e| e.name == name).unwrap().size;
        assert_eq!(find("данные").bytes, 1300);
        assert_eq!(find("данные").files, 2);
        assert_eq!(find("empty").bytes, 0);
        assert_eq!(find("файл.txt").bytes, 30);
        assert!(matches!(
            start(root.join("missing")).recv(),
            Ok(Event::Fail(_))
        ));
        fs::remove_dir_all(root).unwrap();
    }
}
