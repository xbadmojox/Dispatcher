use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::*;
use winreg::RegKey;
pub const NAME: &str = "DispecherMetrics";
pub const KEY: &str = r"SOFTWARE\Dispecher\Metrics";
pub const FILE: &str = r"C:\ProgramData\Dispecher\metrics-v1.db";
pub const ARG: &str = "--metrics-service";

// Keep the verified directory open without FILE_SHARE_DELETE for the writer's lifetime.
pub fn hold(dir: &Path, key: &RegKey, created: bool) -> io::Result<File> {
    let handle = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(dir)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(handle.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY)
        != FILE_ATTRIBUTE_DIRECTORY
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let id = format!(
        "{}-{}-{}",
        info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
    );
    if created {
        key.set_value("FolderId", &id)?;
    } else if key.get_value::<String, _>("FolderId")? != id {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(handle)
}

pub fn matching(
    image: &Path,
    account: Option<&std::ffi::OsStr>,
    kind: windows_service::service::ServiceType,
) -> bool {
    kind == windows_service::service::ServiceType::OWN_PROCESS
        && account == Some(std::ffi::OsStr::new("LocalSystem"))
        && image.as_os_str()
            == std::ffi::OsStr::new(&format!(
                r#""C:\Program Files\Dispecher\dispecher.exe" {ARG}"#
            ))
}
