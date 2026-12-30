//! One confirmed selection per Shell operation. Never retry a failed recycle as a permanent delete.
use crate::{
    scan::Entry,
    ui::bytes,
    win::{H, wide},
};
use std::{
    ffi::c_void,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Recycle,
    Permanent,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: H, text: *const u16, caption: *const u16, flags: u32) -> i32;
}
fn dialog(h: H, title: &str, text: &str, flags: u32) -> i32 {
    unsafe { MessageBoxW(h, wide(text).as_ptr(), wide(title).as_ptr(), flags) }
}
pub fn notify(h: H, msg: &str) {
    dialog(h, "DiskFlow • Удаление", msg, 0x30);
}

fn verify(root: &Path, entry: &Entry) -> Result<PathBuf, String> {
    if !matches!(entry.tag, 'D' | 'F')
        || entry.path.parent() != Some(root)
        || entry.path.file_name().and_then(|s| s.to_str()) != Some(&entry.name)
        || entry.name.ends_with([' ', '.'])
        || entry.name.contains([':', '*', '?'])
    {
        return Err("Выберите обычный файл или папку в текущем каталоге.".into());
    }
    let path = std::path::absolute(&entry.path).map_err(|e| e.to_string())?;
    let m = fs::symlink_metadata(&path).map_err(|e| {
        format!("Не удалось проверить объект.\n\n{e}\n\nОбновите список клавишей F5.")
    })?;
    if m.file_attributes() & 0x400 != 0
        || m.is_dir() != (entry.tag == 'D')
        || m.creation_time() != entry.created
        || m.last_write_time() != entry.time
        || (entry.tag == 'F' && m.len() != entry.size.bytes)
    {
        return Err(
            "Объект изменился после сканирования. Нажмите F5 и выберите его заново.".into(),
        );
    }
    Ok(path)
}
fn prompt(e: &Entry, path: &Path, mode: Mode) -> String {
    let item = if e.tag == 'D' {
        "папку со всем содержимым"
    } else {
        "файл"
    };
    let size = bytes(e.size.bytes);
    let size = if !e.done || e.size.errors + e.size.links > 0 {
        format!("не менее {size} (подсчёт неполный)")
    } else {
        size
    };
    let (action, note) = match mode {
        Mode::Recycle => (
            format!("Переместить {item} в Корзину?"),
            "Место освободится после очистки Корзины. Если Windows предложит удалить объект безвозвратно, можно отказаться.",
        ),
        Mode::Permanent => (
            format!("Удалить {item} безвозвратно?"),
            "Объект не попадёт в Корзину. Отменить это действие в программе нельзя.",
        ),
    };
    format!(
        "{action}\n\n{}\n\nРазмер — {size}\n\n{note}",
        path.display()
    )
}

pub fn request(h: H, root: &Path, entry: &Entry, mode: Mode) -> Result<bool, String> {
    let path = verify(root, entry)?;
    let title = if mode == Mode::Recycle {
        "DiskFlow • В Корзину"
    } else {
        "DiskFlow • Безвозвратное удаление"
    };
    // MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING. Only an explicit IDYES proceeds.
    if dialog(h, title, &prompt(entry, &path, mode), 0x134) != 6 {
        return Ok(false);
    }
    if verify(root, entry)? != path {
        return Err("Путь изменился. Обновите список.".into());
    }
    let op = Operation::prepare(h, &path, mode)?;
    op.perform()?;
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Ok(_) => Err("Объект остался на месте. Обновите список клавишей F5.".into()),
        Err(e) => Err(format!("Не удалось проверить результат операции.\n\n{e}")),
    }
}

// Windows SDK: CLSID_FileOperation, IID_IFileOperation, IID_IShellItem.
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const CLASS: Guid = Guid(
    0x3ad05575,
    0x8857,
    0x4850,
    [0x92, 0x77, 0x11, 0xb8, 0x5b, 0xdb, 0x8e, 0x09],
);
const OP: Guid = Guid(
    0x947aab5f,
    0x0a5c,
    0x4c13,
    [0xb4, 0xd6, 0x4b, 0xf7, 0x83, 0x6f, 0xc9, 0xf8],
);
const ITEM: Guid = Guid(
    0x43826d1e,
    0xe718,
    0x42ee,
    [0xbc, 0x55, 0xa1, 0xe2, 0x61, 0xc3, 0x7b, 0xfe],
);
type Raw = *mut c_void;
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoCreateInstance(
        class: *const Guid,
        outer: Raw,
        ctx: u32,
        iid: *const Guid,
        out: *mut Raw,
    ) -> i32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHCreateItemFromParsingName(
        path: *const u16,
        ctx: *const c_void,
        iid: *const Guid,
        out: *mut Raw,
    ) -> i32;
}
#[repr(C)]
struct Unknown {
    query_and_addref: [usize; 2],
    release: unsafe extern "system" fn(Raw) -> u32,
}
#[repr(C)]
struct FileOperationTable {
    base: Unknown,
    advise_unadvise: [usize; 2],
    flags: unsafe extern "system" fn(Raw, u32) -> i32,
    progress_properties: [usize; 3],
    owner: unsafe extern "system" fn(Raw, H) -> i32,
    apply_rename_move_copy: [usize; 8],
    delete: unsafe extern "system" fn(Raw, Raw, Raw) -> i32,
    delete_many_and_new: [usize; 2],
    perform: unsafe extern "system" fn(Raw) -> i32,
    aborted: unsafe extern "system" fn(Raw, *mut i32) -> i32,
}
struct Com(Raw);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let table = *(self.0 as *const *const Unknown);
            ((*table).release)(self.0);
        }
    }
}
fn check(hr: i32) -> Result<(), String> {
    if hr >= 0 {
        return Ok(());
    }
    if hr as u32 == 0x800704c7 {
        return Err("Удаление отменено.".into());
    }
    let code = if hr as u32 >> 16 == 0x8007 {
        hr & 0xffff
    } else {
        hr
    };
    Err(format!(
        "Windows не удалось выполнить операцию.\n\n{} (0x{hr:08X})",
        std::io::Error::from_raw_os_error(code)
    ))
}
struct Operation {
    op: Com,
    _item: Com,
}
const NO_CONNECTED_ELEMENTS: u32 = 0x2000;
const WANT_NUKE_WARNING: u32 = 0x4000;
const RECYCLE_ON_DELETE: u32 = 0x80000;
const ADD_UNDO_RECORD: u32 = 0x20000000;
fn flags(mode: Mode) -> u32 {
    NO_CONNECTED_ELEMENTS
        | match mode {
            Mode::Recycle => WANT_NUKE_WARNING | RECYCLE_ON_DELETE | ADD_UNDO_RECORD | 0x40,
            Mode::Permanent => 0,
        }
}
impl Operation {
    fn prepare(owner: H, path: &Path, mode: Mode) -> Result<Self, String> {
        unsafe {
            let mut ptr = null_mut();
            check(CoCreateInstance(&CLASS, null_mut(), 1, &OP, &mut ptr))?;
            let op = Com(ptr);
            let table = &**(op.0 as *const *const FileOperationTable);
            check((table.owner)(op.0, owner))?;
            check((table.flags)(op.0, flags(mode)))?;
            ptr = null_mut();
            check(SHCreateItemFromParsingName(
                wide(path).as_ptr(),
                null(),
                &ITEM,
                &mut ptr,
            ))?;
            let item = Com(ptr);
            check((table.delete)(op.0, item.0, null_mut()))?;
            Ok(Self { op, _item: item })
        }
    }
    fn perform(self) -> Result<(), String> {
        unsafe {
            let table = &**(self.op.0 as *const *const FileOperationTable);
            let hr = (table.perform)(self.op.0);
            let mut aborted = 0;
            check((table.aborted)(self.op.0, &mut aborted))?;
            if aborted != 0 {
                return Err("Операция отменена или не завершена. Список будет обновлён.".into());
            }
            check(hr)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Event, start};
    #[test]
    fn explicit_modes() {
        assert_ne!(flags(Mode::Recycle) & RECYCLE_ON_DELETE, 0);
        assert_ne!(flags(Mode::Recycle) & WANT_NUKE_WARNING, 0);
        assert_eq!(
            flags(Mode::Permanent) & (RECYCLE_ON_DELETE | ADD_UNDO_RECORD | 0x40),
            0
        );
        for mode in [Mode::Recycle, Mode::Permanent] {
            assert_eq!(flags(mode) & 0x10, 0);
        }
    }
    #[test]
    fn shell_removes_only_the_disposable_test_file() {
        // Only operate on a newly created file next to this test binary.
        let exe = std::env::current_exe().unwrap();
        let root = exe
            .parent()
            .unwrap()
            .join(format!("shell-check-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let file = root.join("одноразовый файл.txt");
        let neighbor = root.join("другой файл.txt");
        fs::File::create_new(&file).unwrap();
        fs::File::create_new(&neighbor).unwrap();
        assert!(unsafe { crate::win::OleInitialize(0) } >= 0);
        let op = Operation::prepare(0, &file, Mode::Permanent).unwrap();
        // Suppress shell dialogs only in this disposable fixture.
        unsafe {
            let table = &**(op.op.0 as *const *const FileOperationTable);
            check((table.flags)(op.op.0, flags(Mode::Permanent) | 0x614)).unwrap();
        }
        op.perform().unwrap();
        assert!(!file.try_exists().unwrap());
        assert!(neighbor.is_file());
        fs::remove_file(neighbor).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn shell_queue_without_execution() {
        let root = std::env::current_dir()
            .unwrap()
            .join(format!("test-delete-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let folder = root.join("тестовая папка");
        fs::create_dir(&folder).unwrap();
        let file = root.join("данные 1.txt");
        fs::write(&file, b"abc").unwrap();
        let mut items = vec![];
        for msg in start(root.clone()) {
            if let Event::Add(v) = msg {
                items.extend(v);
            }
        }
        assert_eq!(items.len(), 2);
        let hr = unsafe { crate::win::OleInitialize(0) };
        assert!(hr >= 0);
        for e in &items {
            let p = verify(&root, e).unwrap();
            assert!(verify(&folder, e).is_err());
            for mode in [Mode::Recycle, Mode::Permanent] {
                assert!(prompt(e, &p, mode).contains(p.to_str().unwrap()));
                let operation = Operation::prepare(0, &p, mode).unwrap();
                drop(operation); // cancel before PerformOperations
                assert!(p.exists());
            }
        }
        fs::write(&file, b"changed").unwrap();
        let entry = items.iter().find(|e| e.tag == 'F').unwrap();
        assert!(verify(&root, entry).is_err());
        fs::remove_file(&file).unwrap();
        assert!(verify(&root, entry).is_err());
        fs::remove_dir(folder).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
