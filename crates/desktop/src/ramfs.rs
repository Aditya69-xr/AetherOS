//! Bounded flat directories for the /tmp and /home mounts.
use alloc::{collections::BTreeMap, string::String, vec::Vec};
use zeroize::Zeroize;
#[derive(Default, Clone)]
pub(super) struct Files(BTreeMap<String, String>);
impl Drop for Files {
    fn drop(&mut self) {
        for (mut name, mut data) in core::mem::take(&mut self.0) {
            name.zeroize();
            data.zeroize();
        }
    }
}
type Result<T> = core::result::Result<T, &'static str>;
fn name(n: &str) -> Result<&str> {
    if !(1..=48).contains(&n.len())
        || n.starts_with('.')
        || !n
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err("Invalid name. Use letters, digits, dot, dash or underscore.");
    }
    Ok(n)
}
impl Files {
    pub fn pack(&self) -> Result<String> {
        let mut out = zeroize::Zeroizing::new(String::with_capacity(8192));
        out.push_str("HOME1\n");
        for (name, body) in &self.0 {
            let header = zeroize::Zeroizing::new(alloc::format!("{name} {}\n", body.len()));
            if out.len() + header.len() + body.len() > 8192 {
                return Err("Home is full (8 KiB including names).");
            }
            out.push_str(&header);
            out.push_str(body);
        }
        Ok(core::mem::take(&mut *out))
    }
    pub fn unpack(record: &str) -> Option<Self> {
        if record.len() > 8192 || !record.bytes().all(|b| b == 10 || (32..127).contains(&b)) {
            return None;
        }
        let mut rest = record.strip_prefix("HOME1\n")?;
        let mut files = Self::default();
        while !rest.is_empty() {
            let (header, data) = rest.split_once('\n')?;
            let (n, len) = header.split_once(' ')?;
            name(n).ok()?;
            let len = len.parse::<usize>().ok()?;
            if len > 4096 || files.len() >= 16 || files.0.contains_key(n) {
                return None;
            }
            files.0.insert(n.into(), data.get(..len)?.into());
            rest = &data[len..];
        }
        Some(files)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
    pub fn list(&self) -> String {
        if self.0.is_empty() {
            return "Empty directory".into();
        }
        let mut line = String::new();
        for n in self.0.keys() {
            if !line.is_empty() {
                line.push_str("   ")
            }
            line.push_str(n)
        }
        line
    }
    pub fn read(&self, path: &str) -> Result<&str> {
        self.lookup(path.strip_prefix("/tmp/").ok_or("Use /tmp/name")?)
    }
    pub fn lookup(&self, path: &str) -> Result<&str> {
        self.0
            .get(name(path)?)
            .map(String::as_str)
            .ok_or("File not found.")
    }
    pub fn edit(&mut self, line: &str) -> Result<&'static str> {
        self.edit_at(line, "/tmp/")
    }
    pub fn edit_at(&mut self, line: &str, mount: &str) -> Result<&'static str> {
        let relative = |path: &str| -> Result<String> {
            Ok(name(
                path.trim()
                    .strip_prefix(mount)
                    .ok_or("Use /tmp/name or /home/name.")?,
            )?
            .into())
        };
        if let Some(path) = line
            .strip_prefix("rm ")
            .or_else(|| line.strip_prefix("del "))
        {
            let (mut key, mut body) = self
                .0
                .remove_entry(&relative(path)?)
                .ok_or("File not found.")?;
            key.zeroize();
            body.zeroize();
            return Ok("Removed from /tmp.");
        }
        let (value, path, append) = if let Some(path) = line.strip_prefix("touch ") {
            ("", path, true)
        } else {
            let rest = line
                .strip_prefix("echo ")
                .ok_or("Use echo text > /tmp/name")?;
            if let Some((v, p)) = rest.split_once(" >> ") {
                (v, p, true)
            } else if let Some((v, p)) = rest.split_once(" > ") {
                (v, p, false)
            } else {
                return Err("Use echo text > /tmp/name");
            }
        };
        let n = relative(path)?;
        let old = self.0.get(&n);
        if old.is_none() && self.len() >= 16 {
            return Err("Directory file limit reached (16).");
        }
        let start = if append {
            old.map_or(0, String::len)
        } else {
            0
        };
        let newline = usize::from(!value.is_empty());
        if start + value.len() + newline > 4096 {
            return Err("File too large (4096 bytes).");
        }
        let dst = self.0.entry(n).or_default();
        if !append {
            dst.zeroize()
        }
        if newline != 0 {
            if dst.capacity() < 4096 {
                let mut fresh = String::with_capacity(4096);
                fresh.push_str(dst);
                dst.zeroize();
                *dst = fresh;
            }
            dst.push_str(value);
            dst.push('\n')
        }
        Ok("Saved in RAM.")
    }
}
#[test]
fn bounded_directory_and_atomic_failure() {
    let mut files = Files::default();
    for bad in [
        "",
        "/tmp/",
        "/tmp/..",
        "/tmp/../notes",
        "/tmp/a/b",
        "/tmp/a:b",
        "/tmp/a\\b",
        "/notes/x",
        "/tmp/.x",
    ] {
        assert!(files.edit(&alloc::format!("touch {bad}")).is_err())
    }
    files.edit("echo one > /tmp/x").unwrap();
    files.edit("echo two >> /tmp/x").unwrap();
    files.edit("touch /tmp/x").unwrap();
    assert!(files
        .edit(&alloc::format!("echo {} >> /tmp/x", "z".repeat(4090)))
        .is_err());
    assert_eq!(files.read("/tmp/x"), Ok("one\ntwo\n"));
    for i in 0..15 {
        files.edit(&alloc::format!("touch /tmp/{i}")).unwrap();
    }
    assert!(files.edit("touch /tmp/full").is_err());
    files.edit("del /tmp/x").unwrap();
    assert!(files.read("/tmp/x").is_err());
}
