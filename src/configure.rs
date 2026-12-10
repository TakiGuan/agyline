use super::{json_escape, JsonParser, JsonValue};
use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::{env, process};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const FIELDS: [(&str, &str); 2] = [("statusLine", "--no-title"), ("title", "--title")];

// 保留原始值文本，避免重写未知字段时丢失大整数精度或改变转义。
struct Object(Vec<(String, String)>);

impl Object {
    fn parse(input: &str) -> Result<Self> {
        let input = input.strip_prefix('\u{feff}').unwrap_or(input);
        let mut p = JsonParser {
            bytes: input.as_bytes(),
            pos: 0,
            depth: 0,
            strict_strings: true,
        };
        p.skip_ws();
        if p.peek() != Some(b'{') {
            return Err("Settings must be a JSON object".into());
        }
        p.pos += 1;
        p.skip_ws();
        let mut entries = Vec::new();
        if p.peek() != Some(b'}') {
            loop {
                if p.peek() != Some(b'"') {
                    return Err("Invalid JSON field name".into());
                }
                let key = p.parse_string()?;
                if entries.iter().any(|(name, _)| name == &key) {
                    return Err("Duplicate JSON field".into());
                }
                p.skip_ws();
                if p.peek() != Some(b':') {
                    return Err("Expected a colon after the JSON field name".into());
                }
                p.pos += 1;
                p.skip_ws();
                let start = p.pos;
                p.parse_value()?;
                entries.push((key, input[start..p.pos].to_owned()));
                p.skip_ws();
                if p.peek() != Some(b',') {
                    break;
                }
                p.pos += 1;
                p.skip_ws();
            }
        }
        if p.peek() != Some(b'}') {
            return Err("Unterminated JSON object".into());
        }
        p.pos += 1;
        p.skip_ws();
        if p.pos != input.len() {
            return Err("Unexpected content after JSON object".into());
        }
        Ok(Self(entries))
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn set(&mut self, key: &str, value: Option<&str>) {
        match value {
            None => self.0.retain(|(k, _)| k != key),
            Some(v) => match self.0.iter_mut().find(|(k, _)| k == key) {
                Some(entry) => entry.1 = v.into(),
                None => self.0.push((key.into(), v.into())),
            },
        }
    }

    fn render_indented(&self, indent: usize) -> String {
        if self.0.is_empty() {
            return "{}".into();
        }
        let padding = " ".repeat(indent);
        let entries: Vec<_> = self
            .0
            .iter()
            .map(|(k, v)| format!("{padding}  {}: {v}", json_escape(k)))
            .collect();
        format!("{{\n{}\n{padding}}}", entries.join(",\n"))
    }
}

fn shell_arg(value: &str) -> String {
    if cfg!(windows) {
        format!("'{}'", value.replace('\'', "''"))
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

fn invocation(exe: &str) -> String {
    format!(
        "{}{}",
        if cfg!(windows) { "& " } else { "" },
        shell_arg(exe)
    )
}

#[cfg(not(windows))]
fn callback(exe: &str, flag: &str) -> Result<String> {
    let path = if exe
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
    {
        exe.to_owned()
    } else {
        shell_arg(exe)
    };
    Ok(format!("{path} {flag}"))
}

#[cfg(windows)]
fn callback(exe: &str, flag: &str) -> Result<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetShortPathNameW(long: *const u16, short: *mut u16, size: u32) -> u32;
    }
    let safe = |s: &str| {
        !s.chars()
            .any(|c| c.is_whitespace() || c.is_control() || "&()^%!|\"<>;,=".contains(c))
    };
    if safe(exe) {
        return Ok(format!("{exe} {flag}"));
    }
    let long: Vec<_> = exe.encode_utf16().chain(Some(0)).collect();
    let mut short = vec![0; 32768];
    let len = unsafe { GetShortPathNameW(long.as_ptr(), short.as_mut_ptr(), short.len() as u32) }
        as usize;
    if len > 0 && len < short.len() {
        let path = String::from_utf16(&short[..len])?;
        if safe(&path) {
            return Ok(format!("{path} {flag}"));
        }
    }
    // 8.3 被禁用时使用 PowerShell 的编码命令，避开 cmd 对路径引号的处理。
    // 通过 Windows 自带的 PowerShell 生成编码，仅在配置时执行。
    let script = format!(
        "$ErrorActionPreference='Stop';$s=New-Object Diagnostics.ProcessStartInfo;$s.FileName={};$s.Arguments='{flag}';$s.UseShellExecute=$false;$p=[Diagnostics.Process]::Start($s);$p.WaitForExit();exit $p.ExitCode",
        shell_arg(exe)
    );
    let result = process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($env:AGYLINE_CALLBACK))",
        ])
        .env("AGYLINE_CALLBACK", script)
        .output()?;
    if !result.status.success() {
        return Err("Failed to encode the Windows callback command".into());
    }
    let encoded = std::str::from_utf8(&result.stdout)?.trim();
    Ok(format!(
        "powershell.exe -NoProfile -NonInteractive -EncodedCommand {encoded}"
    ))
}

fn installed(raw: Option<&str>, cmd: &str) -> bool {
    let Some(JsonValue::Object(entries)) = raw.and_then(|s| JsonParser::parse(s).ok()) else {
        return false;
    };
    entries.iter().filter(|(k, _)| k == "command").count() == 1
        && entries.iter().filter(|(k, _)| k == "type").count() == 1
        && entries
            .iter()
            .any(|(k, v)| k == "type" && v.as_str() == Some("command"))
        && entries
            .iter()
            .any(|(k, v)| k == "command" && v.as_str() == Some(cmd))
}

fn configured_object(raw: Option<&str>, cmd: &str) -> Result<Object> {
    let mut object = match raw {
        Some(value) if value.starts_with('{') => Object::parse(value)?,
        _ => Object(Vec::new()),
    };
    object.set("type", Some(r#""command""#));
    object.set("command", Some(&json_escape(cmd)));
    Ok(object)
}

fn read_settings(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some(fs::read_to_string(path)?)),
        Ok(_) => Err(format!("Expected a regular settings file: {}", path.display()).into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn write_private(path: &Path, data: &str, original: Option<&Path>, backup: bool) -> Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    let result = (|| -> Result<()> {
        #[cfg(unix)]
        if let Some(src) = original.filter(|_| backup) {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(src)?.permissions().mode() & 0o600;
            f.set_permissions(fs::Permissions::from_mode(mode))?;
        }
        #[cfg(unix)]
        if let Some(src) = original.filter(|_| !backup) {
            // cp -p 保留源文件的权限和 ACL，再使用已经验证的内容写入。
            if !process::Command::new("cp")
                .arg("-p")
                .arg("--")
                .arg(src)
                .arg(path)
                .status()?
                .success()
            {
                return Err("Failed to preserve settings file permissions".into());
            }
            f.set_len(0)?;
        }
        #[cfg(windows)]
        if let Some(src) = original {
            // 先复制访问控制列表，确保敏感内容写入前权限已经生效。
            let result = process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference='Stop'; $acl=Get-Acl -LiteralPath $env:AGYLINE_SRC; if ($env:AGYLINE_BACKUP -eq 'true') { $acl.SetAccessRuleProtection($true,$true) }; Set-Acl -LiteralPath $env:AGYLINE_DEST -AclObject $acl"])
            .env("AGYLINE_SRC", src).env("AGYLINE_DEST", path).env("AGYLINE_BACKUP", backup.to_string()).status()?;
            if !result.success() {
                return Err("Failed to copy the settings ACL".into());
            }
        }
        f.write_all(data.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();
    drop(f);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

// 首次创建时，即使文件系统不支持硬链接，也要在目标已被创建时原子地失败。
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    #[cfg(target_os = "linux")]
    let status = unsafe {
        extern "C" {
            fn renameat2(
                old_dir: i32,
                old: *const std::ffi::c_char,
                new_dir: i32,
                new: *const std::ffi::c_char,
                flags: u32,
            ) -> i32;
        }
        const AT_FDCWD: i32 = -100;
        const RENAME_NOREPLACE: u32 = 1;
        renameat2(
            AT_FDCWD,
            from.as_ptr(),
            AT_FDCWD,
            to.as_ptr(),
            RENAME_NOREPLACE,
        )
    };
    #[cfg(target_os = "macos")]
    let status = unsafe {
        extern "C" {
            fn renamex_np(
                old: *const std::ffi::c_char,
                new: *const std::ffi::c_char,
                flags: u32,
            ) -> i32;
        }
        const RENAME_EXCL: u32 = 4;
        renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL)
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileW(from: *const u16, to: *const u16) -> i32;
    }
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    if unsafe { MoveFileW(wide(from).as_ptr(), wide(to).as_ptr()) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn rename_new(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn run() -> Result<()> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| "arguments must be valid UTF-8")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let (replace, restore) = match args.as_slice() {
        [a] if a == "--configure" => (false, None),
        [a, b] if a == "--configure" && b == "--replace" => (true, None),
        [a, b] if a == "--restore" => (false, Some(b.as_str())),
        _ => return Err("Usage: --configure [--replace] or --restore <backup|--new>".into()),
    };
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .ok_or("User profile directory is unavailable")?;
    let dir = PathBuf::from(home).join(".gemini").join("antigravity-cli");
    fs::create_dir_all(&dir)?;
    let path = dir.join("settings.json");
    let exe = env::current_exe()?;
    let exe = exe
        .to_str()
        .ok_or("Executable path must be valid Unicode")?;
    #[cfg(windows)]
    let exe = exe
        .strip_prefix(r"\\?\")
        .filter(|path| !path.starts_with(r"UNC\"))
        .unwrap_or(exe);
    // 文件锁随进程结束释放，保留锁文件避免两个进程锁到不同 inode。
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".agyline-config.lock"))?;
    lock.try_lock()
        .map_err(|e| format!("Could not lock settings. Retry later ({e})"))?;
    let current = read_settings(&path)?;
    let mut doc = Object::parse(current.as_deref().unwrap_or("{}"))
        .map_err(|e| format!("Could not parse {} ({e})", path.display()))?;
    let previous = match restore {
        None | Some("--new") => Object(Vec::new()),
        Some(file) => Object::parse(&fs::read_to_string(file)?)?,
    };
    let mut changed = false;
    for (key, flag) in FIELDS {
        let cmd = callback(exe, flag)?;
        let raw = doc.get(key);
        if restore.is_some() {
            if raw == previous.get(key) || installed(previous.get(key), &cmd) {
                continue;
            }
            let expected = configured_object(previous.get(key), &cmd)?;
            let now = raw.and_then(|value| Object::parse(value).ok());
            if !installed(raw, &cmd)
                || !now.is_some_and(|obj| {
                    obj.0.len() == expected.0.len()
                        && expected
                            .0
                            .iter()
                            .all(|(k, v)| k == "type" || k == "command" || obj.get(k) == Some(v))
                })
            {
                return Err(format!("Restore stopped because {key} has changed").into());
            }
            doc.set(key, previous.get(key));
        } else {
            if installed(raw, &cmd) {
                continue;
            }
            if raw.is_some() && !replace {
                return Err(format!(
                    "{key} is already configured. To replace it, run {} --configure --replace",
                    invocation(exe)
                )
                .into());
            }
            let updated = configured_object(raw, &cmd)?.render_indented(2);
            doc.set(key, Some(&updated));
        }
        changed = true;
    }
    if !changed {
        println!("Settings already match: {}", path.display());
        return Ok(());
    }
    let output = format!("{}\n", doc.render_indented(0));
    Object::parse(&output)?;
    let id = format!("{}-{}", super::now_unix_ms(), process::id());
    let source = current.as_ref().map(|_| path.as_path());
    let backup = dir.join(format!("settings.json.agyline-{id}.bak"));
    if let Some(data) = &current {
        write_private(&backup, data, source, true)?;
        println!("Backup saved: {}", backup.display());
    }
    let temp = dir.join(format!(".settings-{id}.tmp"));
    write_private(&temp, &output, source, false)?;
    let commit = || -> Result<()> {
        if read_settings(&path)? != current {
            return Err("Settings changed while configuring. Please retry.".into());
        }
        if current.is_none() {
            match fs::hard_link(&temp, &path) {
                Ok(()) => {
                    let _ = fs::remove_file(&temp);
                }
                Err(e)
                    if e.kind() == io::ErrorKind::Unsupported
                        || e.kind() == io::ErrorKind::PermissionDenied
                        || (cfg!(windows) && e.raw_os_error() == Some(1)) =>
                {
                    rename_new(&temp, &path)?;
                }
                Err(e) => return Err(e.into()),
            }
        } else {
            fs::rename(&temp, &path)?;
        }
        Ok(())
    };
    if let Err(e) = commit() {
        let _ = fs::remove_file(temp);
        return Err(e);
    }
    println!("Updated settings: {}", path.display());
    if restore.is_none() {
        let arg = if current.is_some() {
            shell_arg(backup.to_str().ok_or("Backup path must be valid Unicode")?)
        } else {
            "--new".into()
        };
        println!("Restore command: {} --restore {arg}", invocation(exe));
    }
    Ok(())
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
mod tests {
    use super::*;

    #[test]
    fn rename_new_preserves_concurrently_created_settings() {
        let dir = env::temp_dir().join(format!(
            "agyline-rename-{}-{}",
            process::id(),
            super::super::now_unix_ms()
        ));
        fs::create_dir(&dir).unwrap();
        let temp = dir.join("temporary");
        let settings = dir.join("settings.json");
        fs::write(&temp, "new").unwrap();
        fs::write(&settings, "existing").unwrap();
        assert_eq!(
            rename_new(&temp, &settings).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&settings).unwrap(), b"existing");
        fs::remove_file(&settings).unwrap();
        rename_new(&temp, &settings).unwrap();
        assert_eq!(fs::read(&settings).unwrap(), b"new");
        fs::remove_dir_all(dir).unwrap();
    }
}
