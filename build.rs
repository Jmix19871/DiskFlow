//! Build a small x86-64 COFF resource object directly. This keeps the GNU build
//! offline and avoids a separate dependency on windres or the Windows SDK.
use std::{env, fs, path::PathBuf};

#[derive(Default)]
struct Buf(Vec<u8>);
impl Buf {
    fn at(&self) -> u32 {
        self.0.len() as u32
    }
    fn u16(&mut self, n: u16) {
        self.0.extend(n.to_le_bytes())
    }
    fn u32(&mut self, n: u32) {
        self.0.extend(n.to_le_bytes())
    }
    fn bytes(&mut self, data: &[u8]) {
        self.0.extend_from_slice(data)
    }
    fn align(&mut self) {
        self.0.resize(self.0.len().next_multiple_of(4), 0)
    }
    fn text(&mut self, s: &str) {
        for x in s.encode_utf16().chain([0]) {
            self.u16(x)
        }
    }
    fn block(&mut self, key: &str, len: u16, text: bool, body: impl FnOnce(&mut Self)) {
        self.align();
        let start = self.0.len();
        self.u16(0);
        self.u16(len);
        self.u16(text as u16);
        self.text(key);
        self.align();
        body(self);
        let size = u16::try_from(self.0.len() - start).unwrap();
        self.0[start..start + 2].copy_from_slice(&size.to_le_bytes());
    }
}
fn version_resource() -> Vec<u8> {
    let version = env!("CARGO_PKG_VERSION");
    let major: u16 = env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap();
    let minor: u16 = env!("CARGO_PKG_VERSION_MINOR").parse().unwrap();
    let patch: u16 = env!("CARGO_PKG_VERSION_PATCH").parse().unwrap();
    let hi = ((major as u32) << 16) | minor as u32;
    let lo = (patch as u32) << 16;
    let mut b = Buf::default();
    b.block("VS_VERSION_INFO", 52, false, |b| {
        for v in [
            0xfeef04bd, 0x10000, hi, lo, hi, lo, 63, 0, 0x40004, 1, 0, 0, 0,
        ] {
            b.u32(v);
        }
        b.block("StringFileInfo", 0, true, |b| {
            b.block("041904B0", 0, true, |b| {
                for (key, val) in [
                    ("FileDescription", "DiskFlow — размеры папок"),
                    ("FileVersion", version),
                    ("InternalName", "DiskFlow"),
                    ("OriginalFilename", "DiskFlow.exe"),
                    ("ProductName", "DiskFlow"),
                    ("ProductVersion", version),
                ] {
                    b.block(key, val.encode_utf16().count() as u16 + 1, true, |b| {
                        b.text(val)
                    });
                }
            })
        });
        b.block("VarFileInfo", 0, true, |b| {
            b.block("Translation", 4, false, |b| {
                b.u16(0x419);
                b.u16(1200);
            })
        });
    });
    b.0
}

type Group = (u32, Vec<Vec<u8>>);
fn icons(ico: &[u8]) -> Vec<Group> {
    assert_eq!(&ico[..4], &[0, 0, 1, 0]);
    let n = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = Buf::default();
    group.bytes(&ico[..6]);
    let mut images = Vec::new();
    for id in 1..=n {
        let row = &ico[6 + 16 * (id as usize - 1)..][..16];
        let size = u32::from_le_bytes(row[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(row[12..].try_into().unwrap()) as usize;
        images.push(ico[offset..offset + size].to_vec());
        group.bytes(&row[..12]);
        group.u16(id);
    }
    // RT_ICON, RT_GROUP_ICON, RT_VERSION. IDs in each group start at 1.
    vec![
        (3, images),
        (14, vec![group.0]),
        (16, vec![version_resource()]),
    ]
}
fn directory(b: &mut Buf, n: usize) {
    b.bytes(&[0; 14]);
    b.u16(n as u16);
}
fn resources(groups: &[Group]) -> (Buf, Vec<u32>) {
    // Type -> resource ID -> language -> data entry -> payload.
    let mut b = Buf::default();
    let high_bit = 1 << 31;
    directory(&mut b, groups.len());
    let mut pos = 16 + groups.len() as u32 * 8;
    for (id, entries) in groups {
        b.u32(*id);
        b.u32(high_bit | pos);
        pos += 16 + entries.len() as u32 * 8;
    }
    for (_, entries) in groups {
        directory(&mut b, entries.len());
        for id in 1..=entries.len() {
            b.u32(id as u32);
            b.u32(high_bit | pos);
            pos += 24;
        }
    }
    let all: Vec<_> = groups.iter().flat_map(|g| g.1.iter()).collect();
    for _ in &all {
        directory(&mut b, 1);
        b.u32(0x419);
        b.u32(pos);
        pos += 16;
    }
    let mut rvas = vec![];
    for data in &all {
        rvas.push(b.at());
        b.u32(pos);
        b.u32(data.len() as u32);
        b.u32(0);
        b.u32(0);
        pos += (data.len() as u32).next_multiple_of(4);
    }
    for data in all {
        b.bytes(data);
        b.align();
    }
    assert_eq!(b.at(), pos);
    (b, rvas)
}
fn object(data: Buf, relocations: Vec<u32>) -> Vec<u8> {
    let mut b = Buf::default();
    let reloc = 60 + data.at();
    let sym = reloc + relocations.len() as u32 * 10;
    b.u16(0x8664);
    b.u16(1);
    b.u32(0);
    b.u32(sym);
    b.u32(1);
    b.u32(0);
    b.bytes(b".rsrc\0\0\0");
    b.bytes(&[0; 8]);
    b.u32(data.at());
    b.u32(60);
    b.u32(reloc);
    b.u32(0);
    b.u16(relocations.len() as u16);
    b.u16(0);
    b.u32(0x40300040); // initialized, read-only, DWORD alignment
    b.bytes(&data.0);
    for offset in relocations {
        b.u32(offset);
        b.u32(0);
        b.u16(3); // IMAGE_REL_AMD64_ADDR32NB
    }
    b.bytes(b".rsrc\0\0\0");
    b.u32(0);
    b.u16(1);
    b.u16(0);
    b.u16(3);
    b.u32(4); // empty string table
    b.0
}
fn main() {
    assert_eq!(
        env::var("CARGO_CFG_TARGET_OS").unwrap(),
        "windows",
        "DiskFlow requires Windows"
    );
    assert_eq!(
        env::var("CARGO_CFG_TARGET_ARCH").unwrap(),
        "x86_64",
        "DiskFlow requires x64"
    );
    println!("cargo:rerun-if-changed=assets/DiskFlow.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let (data, relocs) = resources(&icons(include_bytes!("assets/DiskFlow.ico")));
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("diskflow-res.obj");
    fs::write(&path, object(data, relocs)).unwrap();
    println!("cargo:rustc-link-arg={}", path.display());
}
