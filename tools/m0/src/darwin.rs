//! Darwin arm64 ABI, from sys/resource.h, sys/sysctl.h and mach/vm_statistics.h.
//! Only this standalone tool calls libSystem. Never read process argv or paths.
use super::{Machine, Process, Result, Source};
use std::ffi::{c_char, c_void, CStr};
use std::mem::size_of;

#[repr(C)]
#[derive(Default)]
struct UsageV2 {
    uuid: [u8; 16],
    user: u64,
    system: u64,
    counters: [u64; 5],
    footprint: u64,
    start: u64,
    remaining: [u64; 9],
}

#[repr(C)]
#[derive(Default)]
struct VmStats {
    free: u32,
    active: u32,
    inactive: u32,
    wired: u32,
    events: [u64; 9],
    purgeable: u32,
    speculative: u32,
    compression_events: [u64; 4],
    compressor: u32,
    throttled: u32,
    external: u32,
    internal: u32,
    uncompressed: u64,
    swapped: u64,
}

#[repr(C)]
#[derive(Default)]
struct Swap {
    total: u64,
    available: u64,
    used: u64,
    page_size: u32,
    encrypted: i32,
}

const _: () = {
    assert!(size_of::<UsageV2>() == 160);
    assert!(size_of::<VmStats>() == 160);
    assert!(size_of::<Swap>() == 32);
};

extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, data: *mut UsageV2) -> i32;
    fn mach_host_self() -> u32;
    fn host_statistics64(host: u32, flavor: i32, out: *mut VmStats, count: *mut u32) -> i32;
    fn getpagesize() -> i32;
    fn sysctlbyname(
        name: *const c_char,
        out: *mut c_void,
        size: *mut usize,
        new: *const c_void,
        new_len: usize,
    ) -> i32;
}

// Call only with integer-only output layouts of the matching Darwin sysctl.
unsafe fn read_sysctl<T: Default>(name: &CStr) -> Result<T> {
    let mut out = T::default();
    let mut len = size_of::<T>();
    if sysctlbyname(
        name.as_ptr(),
        std::ptr::addr_of_mut!(out).cast(),
        &mut len,
        std::ptr::null(),
        0,
    ) != 0
        || len != size_of::<T>()
    {
        return Err("missing or incompatible system counter");
    }
    Ok(out)
}

pub struct Sampler {
    host: u32,
    page: u64,
}

impl Sampler {
    pub fn new() -> Result<Self> {
        let version = std::process::Command::new("/usr/bin/sw_vers")
            .arg("-productVersion")
            .output()
            .map_err(|_| "cannot check macOS version")?;
        let major = std::str::from_utf8(&version.stdout)
            .ok()
            .and_then(|s| s.split('.').next()?.parse::<u32>().ok());
        if !version.status.success() || !matches!(major, Some(14..)) {
            return Err("requires macOS 14+");
        }
        // One host right for the lifetime of this short-lived tool.
        let (host, page) = unsafe { (mach_host_self(), getpagesize()) };
        if host == 0 || page <= 0 {
            return Err("host unavailable");
        }
        Ok(Self {
            host,
            page: page as u64,
        })
    }
}

impl Source for Sampler {
    fn process(&self, pid: i32) -> Result<Process> {
        let mut data = UsageV2::default();
        // RUSAGE_INFO_V2 writes exactly one rusage_info_v2.
        if unsafe { proc_pid_rusage(pid, 2, &mut data) } != 0 || data.footprint == 0 {
            return Err("PID unavailable or footprint unreadable; discard this run");
        }
        Ok(Process {
            start: data.start,
            footprint: data.footprint,
            cpu_ticks: data.user + data.system,
        })
    }

    fn machine(&self) -> Result<Machine> {
        let mut vm = VmStats::default();
        // HOST_VM_INFO64 counts 32-bit words. Rev1 includes internal_page_count.
        let mut count = (size_of::<VmStats>() / 4) as u32;
        if unsafe { host_statistics64(self.host, 4, &mut vm, &mut count) } != 0 || count < 38 {
            return Err("host VM statistics unavailable");
        }
        let swap: Swap = unsafe { read_sysctl(c"vm.swapusage")? };
        let pressure: u32 = unsafe { read_sysctl(c"kern.memorystatus_vm_pressure_level")? };
        let anonymous = vm
            .internal
            .checked_sub(vm.purgeable)
            .ok_or("inconsistent VM counters")?;
        let compressed = vm.compressor as u64 * self.page;
        Ok(Machine {
            used_estimate: (anonymous as u64 + vm.wired as u64) * self.page + compressed,
            compressed,
            swap: swap.used,
            pressure,
        })
    }
}
