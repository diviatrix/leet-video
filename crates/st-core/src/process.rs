//! Child-process helpers shared by every crate that shells out to tools.

/// Windows `CREATE_NO_WINDOW`: spawn without attaching a console.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Build a child process for an external tool (ffmpeg, ffprobe, curl, …)
/// that never flashes a console window on Windows.
///
/// The returned [`std::process::Command`] can be used directly, or wrapped
/// with `tokio::process::Command::from_std` for async use.
pub fn tool_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
