//! Small flat scratch directory. No disk driver, parent paths or host paths.
use alloc::{collections::BTreeMap, string::String};
#[derive(Default)]
pub(super) struct Files(BTreeMap<String, String>);
type Result<T> = core::result::Result<T, &'static str>;
fn name(path: &str) -> Result<&str> {
    let n = path
        .strip_prefix("/tmp/")
        .ok_or("Use /tmp/name for temporary files.")?;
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
    pub fn len(&self) -> usize {
        self.0.len()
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
        self.0
            .get(name(path)?)
            .map(String::as_str)
            .ok_or("File not found.")
    }
    pub fn edit(&mut self, line: &str) -> Result<&'static str> {
        if let Some(path) = line
            .strip_prefix("rm ")
            .or_else(|| line.strip_prefix("del "))
        {
            self.0.remove(name(path.trim())?).ok_or("File not found.")?;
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
        let n = name(path.trim())?;
        let old = self.0.get(n);
        if old.is_none() && self.len() >= 16 {
            return Err("Temporary file limit reached (16).");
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
        let dst = self.0.entry(n.into()).or_default();
        if !append {
            dst.clear()
        }
        if newline != 0 {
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
        assert!(name(bad).is_err())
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
