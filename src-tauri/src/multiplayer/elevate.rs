//! 以管理员身份运行 EasyTier（虚拟网卡需要管理员权限）。
//!
//! 启动器本身不以管理员身份运行。进入房间时用 `ShellExecuteExW` + `runas` 动词（弹出 UAC）
//! 把**启动器自己**以 `--pilot-easytier-host <启动参数文件>` 再启动一次，作为提权的“托管进程”：
//! - 托管进程先核对 easytier-core.exe 的 SHA-256（只运行未修改的官方程序），再把它作为子进程启动，
//!   标准输出写入日志文件，并放进一个“关闭即结束”的作业对象（托管进程意外退出时 easytier-core 也会被系统结束）；
//! - 之后每 300 ms 检查一次：easytier-core 自己退出 → 托管进程退出；启动器创建了停止标记文件 → 结束 easytier-core；
//!   启动器进程已退出（崩溃或被结束）且没有“保留房间”标记文件 → 结束 easytier-core。
//!
//! 这样做是因为非管理员进程无法可靠地结束管理员进程（ShellExecuteEx 返回的句柄能否 TerminateProcess
//! 没有文档保证），而托管进程本身是管理员权限，结束自己的子进程一定可行；启动器只需要写一个文件。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 托管模式的命令行参数
pub const HELPER_ARG: &str = "--pilot-easytier-host";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSpec {
    pub core: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// 启动器进程 id
    pub parent_pid: u32,
    /// 出现这个文件就结束 easytier-core
    pub stop_file: PathBuf,
    /// 存在这个文件时，启动器退出后不结束 easytier-core（“关闭启动器时自动退出房间”关闭）
    pub keep_file: PathBuf,
    /// easytier-core 的标准输出 / 标准错误
    pub log_file: PathBuf,
}

/// 托管进程失败时写出的错误说明：<启动参数文件>.error
pub fn error_file(spec_path: &Path) -> PathBuf {
    let mut s = spec_path.as_os_str().to_os_string();
    s.push(".error");
    PathBuf::from(s)
}

/// 托管进程的句柄（启动器侧）
pub struct HelperProcess {
    #[cfg(windows)]
    handle: usize,
}

#[cfg(windows)]
mod win {
    use std::path::Path;

    use anyhow::{bail, Context};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, TerminateProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

    use super::{HelperProcess, HELPER_ARG};

    /// WaitForSingleObject 的 WAIT_OBJECT_0
    const WAIT_OBJECT_0: u32 = 0;
    /// 用户在 UAC 窗口点了“否”
    const ERROR_CANCELLED: i32 = 1223;

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    impl HelperProcess {
        fn raw(&self) -> HANDLE {
            self.handle as HANDLE
        }

        /// 已退出时返回退出码
        pub fn exit_code(&self) -> Option<u32> {
            // SAFETY: handle 是 ShellExecuteExW 返回的有效进程句柄，直到 Drop 才关闭
            unsafe {
                if WaitForSingleObject(self.raw(), 0) != WAIT_OBJECT_0 {
                    return None;
                }
                let mut code: u32 = 0;
                if GetExitCodeProcess(self.raw(), &mut code) != 0 {
                    Some(code)
                } else {
                    Some(u32::MAX)
                }
            }
        }

        /// 等待进程退出，超时返回 false
        pub fn wait(&self, ms: u32) -> bool {
            // SAFETY: 同上
            unsafe { WaitForSingleObject(self.raw(), ms) == WAIT_OBJECT_0 }
        }

        /// 尽力结束托管进程（非管理员进程可能没有权限，失败时返回 false）
        pub fn terminate(&self) -> bool {
            // SAFETY: 同上
            unsafe { TerminateProcess(self.raw(), 1) != 0 }
        }
    }

    impl Drop for HelperProcess {
        fn drop(&mut self) {
            if self.handle != 0 {
                // SAFETY: 只关闭一次
                unsafe {
                    CloseHandle(self.raw());
                }
            }
        }
    }

    /// 弹出 UAC，以管理员身份启动托管进程（阻塞直到用户在 UAC 窗口里做出选择）
    pub fn launch_helper(spec_path: &Path, owner: Option<usize>) -> anyhow::Result<HelperProcess> {
        let exe = std::env::current_exe().context("无法获取启动器路径")?;
        let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let params = format!("{HELPER_ARG} \"{}\"", spec_path.display());
        let verb = wide(std::ffi::OsStr::new("runas"));
        let file = wide(exe.as_os_str());
        let params_w = wide(std::ffi::OsStr::new(&params));
        let dir_w = wide(dir.as_os_str());

        // SAFETY: SHELLEXECUTEINFOW 是纯数据结构；字符串缓冲区在调用期间一直有效
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.hwnd = owner.unwrap_or(0) as HWND;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params_w.as_ptr();
        info.lpDirectory = dir_w.as_ptr();
        // SW_HIDE：托管进程没有窗口
        info.nShow = 0;
        let ok = unsafe { ShellExecuteExW(&mut info) };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(ERROR_CANCELLED) {
                bail!("你在“用户账户控制”窗口里选择了“否”。创建虚拟网卡需要管理员权限，请重新操作并点“是”");
            }
            bail!("无法以管理员身份启动联机组件：{err}");
        }
        let handle = info.hProcess as usize;
        if handle == 0 {
            bail!("无法获取联机组件进程");
        }
        Ok(HelperProcess { handle })
    }

    // ───────────── 托管进程（管理员权限）─────────────

    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    use sha2::{Digest, Sha256};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::OpenProcess;

    use super::LaunchSpec;
    use crate::multiplayer::easytier::{CORE_EXE, CORE_SHA256};

    /// 进程访问权限 SYNCHRONIZE（只用于等待进程退出）
    const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;

    /// 创建“最后一个句柄关闭时结束所有进程”的作业对象，失败返回 0
    fn kill_on_close_job() -> usize {
        // SAFETY: 参数均为合法指针或空指针；结构体按文档清零后只设置 LimitFlags
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job as usize == 0 {
                return 0;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                CloseHandle(job);
                return 0;
            }
            job as usize
        }
    }

    fn run_helper_inner(spec_path: &Path) -> anyhow::Result<i32> {
        let bytes = std::fs::read(spec_path).context("读取启动参数失败")?;
        let spec: LaunchSpec = serde_json::from_slice(&bytes).context("启动参数格式不正确")?;

        // 只运行未修改的官方 easytier-core
        let file_ok = spec
            .core
            .file_name()
            .map(|n| n.to_string_lossy().eq_ignore_ascii_case(CORE_EXE))
            .unwrap_or(false);
        if !file_ok || spec.core.parent() != Some(spec.cwd.as_path()) {
            bail!("启动参数中的程序路径不正确");
        }
        let core_bytes = std::fs::read(&spec.core).context("读取 easytier-core.exe 失败")?;
        if !hex::encode(Sha256::digest(&core_bytes)).eq_ignore_ascii_case(CORE_SHA256) {
            bail!("easytier-core.exe 校验失败（可能已损坏或被修改），请重新安装 EasyTier");
        }
        drop(core_bytes);

        let log = std::fs::File::create(&spec.log_file).context("创建日志文件失败")?;
        let log_err = log.try_clone().context("创建日志文件失败")?;

        // SAFETY: 只请求 SYNCHRONIZE 权限，失败时返回空句柄
        let parent = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, spec.parent_pid) } as usize;
        let job = kill_on_close_job();

        let mut child = Command::new(&spec.core)
            .args(&spec.args)
            .current_dir(&spec.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            // CREATE_NO_WINDOW
            .creation_flags(0x0800_0000)
            .spawn()
            .context("无法启动 easytier-core.exe")?;
        if job != 0 {
            // SAFETY: job 与子进程句柄都有效
            unsafe {
                AssignProcessToJobObject(job as HANDLE, child.as_raw_handle() as HANDLE);
            }
        }

        let code = loop {
            if let Some(status) = child.try_wait()? {
                break status.code().unwrap_or(1);
            }
            if spec.stop_file.exists() {
                let _ = child.kill();
                let _ = child.wait();
                break 0;
            }
            if parent != 0 && !spec.keep_file.exists() {
                // SAFETY: parent 是有效句柄
                let gone = unsafe { WaitForSingleObject(parent as HANDLE, 0) == WAIT_OBJECT_0 };
                if gone {
                    let _ = child.kill();
                    let _ = child.wait();
                    break 0;
                }
            }
            std::thread::sleep(Duration::from_millis(300));
        };
        // SAFETY: 句柄只关闭一次；关闭作业对象时系统会结束其中残留的进程
        unsafe {
            if parent != 0 {
                CloseHandle(parent as HANDLE);
            }
            if job != 0 {
                CloseHandle(job as HANDLE);
            }
        }
        Ok(code)
    }

    pub fn run_helper(spec_path: &Path) -> i32 {
        match run_helper_inner(spec_path) {
            Ok(code) => code,
            Err(e) => {
                let _ = std::fs::write(super::error_file(spec_path), format!("{e:#}"));
                2
            }
        }
    }
}

#[cfg(windows)]
pub use win::{launch_helper, run_helper};

#[cfg(not(windows))]
impl HelperProcess {
    pub fn exit_code(&self) -> Option<u32> {
        Some(1)
    }
    pub fn wait(&self, _ms: u32) -> bool {
        true
    }
    pub fn terminate(&self) -> bool {
        true
    }
}

#[cfg(not(windows))]
pub fn launch_helper(_spec_path: &Path, _owner: Option<usize>) -> anyhow::Result<HelperProcess> {
    anyhow::bail!("联机功能只支持 Windows")
}

#[cfg(not(windows))]
pub fn run_helper(_spec_path: &Path) -> i32 {
    2
}
