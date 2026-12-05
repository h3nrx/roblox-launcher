use std::collections::{HashMap, HashSet};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{FILETIME, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
    SetInformationJobObject, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
    JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
    JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
};
use windows::Win32::System::Memory::{
    SetProcessWorkingSetSizeEx, QUOTA_LIMITS_HARDWS_MAX_ENABLE, QUOTA_LIMITS_HARDWS_MIN_DISABLE,
};
use windows::Win32::System::ProcessStatus::{
    EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, SetPriorityClass, SetProcessAffinityMask,
    TerminateProcess, WaitForSingleObject, ABOVE_NORMAL_PRIORITY_CLASS,
    BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};

use super::from_wide;
use super::handle::OwnedHandle;
use crate::error::AppResult;

pub const ROBLOX_PLAYER_EXE: &str = "RobloxPlayerBeta.exe";

/// Calls `f(pid, parent_pid, image_name)` for every running process.
fn for_each_process(mut f: impl FnMut(u32, u32, &str)) {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let snap = OwnedHandle::new(snap);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap.raw(), &mut entry).is_ok() {
            loop {
                f(entry.th32ProcessID, entry.th32ParentProcessID, &from_wide(&entry.szExeFile));
                if Process32NextW(snap.raw(), &mut entry).is_err() {
                    break;
                }
            }
        }
    }
}

/// PIDs of every running process whose image name matches `exe` (case-insensitive).
pub fn pids_by_name(exe: &str) -> HashSet<u32> {
    let mut out = HashSet::new();
    for_each_process(|pid, _, name| {
        if name.eq_ignore_ascii_case(exe) {
            out.insert(pid);
        }
    });
    out
}

fn creation_time(h: HANDLE) -> Option<u64> {
    let (mut c, mut e, mut k, mut u) = Default::default();
    unsafe { GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).ok()? };
    Some(filetime_u64(c))
}

/// Every process descended from `root` (children, grandchildren, ...), parents first.
fn descendants(root: u32) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for_each_process(|pid, parent, _| {
        if pid != parent {
            children.entry(parent).or_default().push(pid);
        }
    });
    let mut out = Vec::new();
    let mut queue = vec![root];
    let mut seen = HashSet::from([root]);
    while let Some(p) = queue.pop() {
        for &c in children.get(&p).into_iter().flatten() {
            if seen.insert(c) {
                out.push(c);
                queue.push(c);
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcStats {
    /// Share of total machine CPU, 0–100.
    pub cpu_percent: f32,
    pub working_set_bytes: u64,
    pub private_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ResourceLimits {
    /// Hard CPU cap as a percentage of the whole machine (1–100).
    pub cpu_rate_percent: Option<u8>,
    /// Hard working-set ceiling. Excess pages are paged out, the process keeps running.
    pub working_set_mb: Option<u32>,
    pub priority: Option<Priority>,
    /// Bitmask of logical CPUs the process may run on.
    pub affinity_mask: Option<u64>,
}

impl ResourceLimits {
    pub fn is_empty(&self) -> bool {
        self.cpu_rate_percent.is_none()
            && self.working_set_mb.is_none()
            && self.priority.is_none()
            && self.affinity_mask.is_none()
    }
}

fn filetime_u64(ft: FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

/// A handle to one client process. Holding the handle pins the process object, so a
/// recycled PID can never be mistaken for the client we launched.
pub struct ProcessHandle {
    pid: u32,
    handle: OwnedHandle,
    job: Option<OwnedHandle>,
    cpu_prev: Option<(u64, Instant)>,
    cpus: f64,
}

impl ProcessHandle {
    pub fn open(pid: u32) -> AppResult<Self> {
        let base: PROCESS_ACCESS_RIGHTS =
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
        let full = base | PROCESS_SET_QUOTA | PROCESS_SET_INFORMATION;
        let handle = unsafe { OpenProcess(full, false, pid).or_else(|_| OpenProcess(base, false, pid))? };
        Ok(Self {
            pid,
            handle: OwnedHandle::new(handle),
            job: None,
            cpu_prev: None,
            cpus: std::thread::available_parallelism().map_or(1, |n| n.get()) as f64,
        })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// `Some(code)` once the process has exited.
    pub fn exit_code(&self) -> Option<u32> {
        unsafe {
            if WaitForSingleObject(self.handle.raw(), 0) != WAIT_OBJECT_0 {
                return None;
            }
            let mut code = 0u32;
            GetExitCodeProcess(self.handle.raw(), &mut code).ok()?;
            Some(code)
        }
    }

    /// Ends the client and every process it started (crash handler, helpers), immediately.
    /// A descendant only counts if it was created after the client, so a recycled
    /// parent PID can never pull in an unrelated process.
    pub fn terminate(&self) {
        let born = creation_time(self.handle.raw());
        let tree = descendants(self.pid);
        unsafe {
            let _ = TerminateProcess(self.handle.raw(), 1);
            for pid in tree {
                let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                    continue;
                };
                let h = OwnedHandle::new(h);
                if matches!((born, creation_time(h.raw())), (Some(b), Some(c)) if c >= b) {
                    let _ = TerminateProcess(h.raw(), 1);
                }
            }
        }
    }

    pub fn sample(&mut self) -> ProcStats {
        let mut stats = ProcStats::default();
        unsafe {
            let (mut c, mut e, mut k, mut u) = Default::default();
            if GetProcessTimes(self.handle.raw(), &mut c, &mut e, &mut k, &mut u).is_ok() {
                let busy = filetime_u64(k) + filetime_u64(u);
                let now = Instant::now();
                if let Some((prev_busy, prev_at)) = self.cpu_prev {
                    let wall_100ns = now.duration_since(prev_at).as_nanos() as f64 / 100.0;
                    if wall_100ns > 0.0 {
                        let pct = (busy.saturating_sub(prev_busy)) as f64 / wall_100ns / self.cpus * 100.0;
                        stats.cpu_percent = pct.clamp(0.0, 100.0) as f32;
                    }
                }
                self.cpu_prev = Some((busy, now));
            }
            let mut mem = PROCESS_MEMORY_COUNTERS_EX {
                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                ..Default::default()
            };
            if GetProcessMemoryInfo(
                self.handle.raw(),
                (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
                mem.cb,
            )
            .is_ok()
            {
                stats.working_set_bytes = mem.WorkingSetSize as u64;
                stats.private_bytes = mem.PrivateUsage as u64;
            }
        }
        stats
    }

    /// Asks Windows to page out as much of the working set as possible.
    pub fn trim_working_set(&self) -> AppResult<()> {
        unsafe { EmptyWorkingSet(self.handle.raw())? };
        Ok(())
    }

    /// Applies limits that last only as long as the process. Returns human-readable
    /// warnings for anything that could not be applied, without failing the launch.
    pub fn apply_limits(&mut self, limits: &ResourceLimits) -> Vec<String> {
        let mut warnings = Vec::new();
        let h = self.handle.raw();
        unsafe {
            if let Some(p) = limits.priority {
                let class = match p {
                    Priority::Idle => IDLE_PRIORITY_CLASS,
                    Priority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
                    Priority::Normal => NORMAL_PRIORITY_CLASS,
                    Priority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
                    Priority::High => HIGH_PRIORITY_CLASS,
                };
                if let Err(e) = SetPriorityClass(h, class) {
                    warnings.push(format!("priority not applied: {e}"));
                }
            }
            if let Some(mask) = limits.affinity_mask.filter(|m| *m != 0) {
                if let Err(e) = SetProcessAffinityMask(h, mask as usize) {
                    warnings.push(format!("CPU affinity not applied: {e}"));
                }
            }
            if let Some(mb) = limits.working_set_mb.filter(|m| *m > 0) {
                let max = (mb as usize) * 1024 * 1024;
                if let Err(e) = SetProcessWorkingSetSizeEx(
                    h,
                    1024 * 1024,
                    max,
                    QUOTA_LIMITS_HARDWS_MAX_ENABLE | QUOTA_LIMITS_HARDWS_MIN_DISABLE,
                ) {
                    warnings.push(format!("memory cap not applied: {e}"));
                }
            }
            if let Some(pct) = limits.cpu_rate_percent.filter(|p| (1..100).contains(p)) {
                if let Err(e) = self.apply_cpu_cap(pct) {
                    warnings.push(format!("CPU cap not applied: {e}"));
                }
            }
        }
        warnings
    }

    unsafe fn apply_cpu_cap(&mut self, pct: u8) -> windows::core::Result<()> {
        let job = OwnedHandle::new(CreateJobObjectW(None, windows::core::PCWSTR::null())?);
        let info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
            ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            // CpuRate is in 1/100ths of a percent of total machine CPU.
            Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
                CpuRate: u32::from(pct) * 100,
            },
        };
        SetInformationJobObject(
            job.raw(),
            JobObjectCpuRateControlInformation,
            (&info as *const JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
        )?;
        AssignProcessToJobObject(job.raw(), self.handle.raw())?;
        self.job = Some(job);
        Ok(())
    }
}

/// Wait-state helper for mutexes: `true` if the wait result means we now own it.
pub(crate) fn wait_acquired(result: windows::Win32::Foundation::WAIT_EVENT) -> bool {
    result == WAIT_OBJECT_0 || result == WAIT_ABANDONED
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn terminate_kills_the_whole_process_tree() {
        // cmd.exe starts ping.exe as its own child: a two-level tree like Roblox + crash handler.
        let mut cmd = std::process::Command::new("cmd.exe")
            .args(["/c", "ping -n 60 127.0.0.1 > nul"])
            .spawn()
            .expect("spawn cmd");
        let root = cmd.id();

        let child = (0..50)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(100));
                descendants(root).into_iter().next()
            })
            .expect("ping child appears");

        ProcessHandle::open(root).expect("open root").terminate();
        cmd.wait().expect("root exits");

        let gone = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, child) }
                .map(|h| {
                    let h = OwnedHandle::new(h);
                    unsafe { WaitForSingleObject(h.raw(), 0) == WAIT_OBJECT_0 }
                })
                .unwrap_or(true)
        });
        assert!(gone, "child process {child} survived terminate()");
    }
}
