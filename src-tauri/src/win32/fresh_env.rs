// Programs started from Lucent get Lucent's environment, frozen when Lucent started: a variable added later in
// Windows' settings (user or system) never reached them until Lucent restarted. Explorer refreshes its own copy;
// we do the same before every launch, from the user's current environment block (userenv, as Explorer).

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Adds or updates this process's variables from the registry's current ones (cheap: a few ms).
/// shortcut: a variable deleted in Windows' settings stays until Lucent restarts; remove absent names if asked.
pub fn refresh() {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut token).is_err() {
            return;
        }
        let mut block: *mut core::ffi::c_void = std::ptr::null_mut();
        let made = CreateEnvironmentBlock(&mut block, Some(token), false).is_ok();
        let _ = CloseHandle(token);
        if !made || block.is_null() {
            return;
        }
        // The block ends with an empty string (two NULs in a row).
        let start = block as *const u16;
        let mut len = 0usize;
        while !(*start.add(len) == 0 && *start.add(len + 1) == 0) {
            len += 1;
        }
        let vars = parse_block(std::slice::from_raw_parts(start, len + 1));
        let _ = DestroyEnvironmentBlock(block);
        for (name, value) in vars {
            if std::env::var_os(&name).is_none_or(|v| v != *value) {
                // Process-wide. On Windows the variables live behind the OS's own lock (Get/SetEnvironmentVariableW).
                std::env::set_var(&name, &value);
            }
        }
    }
}

/// `NAME=value\0NAME2=value2\0` (UTF-16) -> pairs; `=C:=C:\…` drive entries and malformed ones are skipped.
fn parse_block(block: &[u16]) -> Vec<(String, String)> {
    block
        .split(|&c| c == 0)
        .filter_map(|entry| {
            let text = String::from_utf16(entry).ok()?;
            let (name, value) = text.split_once('=')?;
            (!name.is_empty()).then(|| (name.to_string(), value.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_block;

    #[test]
    fn reads_an_environment_block() {
        let raw: Vec<u16> = "=C:=C:\\x\0PATH=C:\\a;C:\\b\0LARP_MFG_UNLOCKER=1\0EMPTY=\0EQ=a=b\0".encode_utf16().collect();
        let got = parse_block(&raw);
        assert_eq!(
            got,
            vec![
                ("PATH".to_string(), "C:\\a;C:\\b".to_string()),
                ("LARP_MFG_UNLOCKER".to_string(), "1".to_string()),
                ("EMPTY".to_string(), String::new()),
                ("EQ".to_string(), "a=b".to_string()),
            ]
        );
    }
}
