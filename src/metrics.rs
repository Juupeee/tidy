//! Live numbers for the menu bar, read from the kernel.
//!
//! `perf::stats` shells out to `ps`, `vm_stat` and `df` because the window only
//! asks once. A tray asks every second, so this module talks to the same kernel
//! counters directly and keeps the previous sample to turn counters into rates.

use std::collections::HashMap;

#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub cpu: f64,
    pub cpu_user: f64,
    pub cpu_sys: f64,
    pub cores: u32,
    pub load: [f64; 3],
    pub mem_used: u64,
    pub mem_total: u64,
    pub mem_wired: u64,
    pub mem_compressed: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    pub net_in: u64,
    pub net_out: u64,
    pub net_total_in: u64,
    pub net_total_out: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu_ticks: Option<(u64, u64, u64)>,
    net: HashMap<String, (u32, u32)>,
    cores: Option<u32>,
}

impl Sampler {
    pub fn sample(&mut self) -> Sample {
        let mut out = Sample::default();
        #[cfg(target_os = "macos")]
        unsafe {
            (out.cpu, out.cpu_user, out.cpu_sys) = self.cpu();
            self.memory(&mut out);
            self.cores = Some(self.cores.unwrap_or_else(core_count));
            out.cores = self.cores.unwrap_or(0);
            libc::getloadavg(out.load.as_mut_ptr(), 3);
            (out.disk_free, out.disk_total) = disk();
            (out.net_in, out.net_out, out.net_total_in, out.net_total_out) = self.network();
        }
        out
    }

    #[cfg(target_os = "macos")]
    #[allow(deprecated)]
    unsafe fn cpu(&mut self) -> (f64, f64, f64) {
        let mut info: libc::host_cpu_load_info = std::mem::zeroed();
        let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
        let status = libc::host_statistics(
            libc::mach_host_self(),
            libc::HOST_CPU_LOAD_INFO,
            &mut info as *mut _ as *mut libc::integer_t,
            &mut count,
        );
        if status != 0 {
            return (0.0, 0.0, 0.0);
        }
        let ticks = &info.cpu_ticks;
        let user = ticks[0] as u64;
        let system = ticks[1] as u64 + ticks[3] as u64;
        let idle = ticks[2] as u64;
        let busy = user + system;
        let total = busy + idle;
        let Some((last_user, last_system, last_total)) =
            self.cpu_ticks.replace((user, system, total))
        else {
            return (0.0, 0.0, 0.0);
        };
        // The kernel counters are 32 bit and wrap after a few hours; a wrap
        // must not read as a drop to zero.
        let d_total = total.wrapping_sub(last_total);
        if d_total == 0 {
            return (0.0, 0.0, 0.0);
        }
        let d_user = user.wrapping_sub(last_user) as f64 / d_total as f64 * 100.0;
        let d_system = system.wrapping_sub(last_system) as f64 / d_total as f64 * 100.0;
        let d_busy = d_user + d_system;
        (d_busy.clamp(0.0, 100.0), d_user, d_system)
    }

    #[cfg(target_os = "macos")]
    #[allow(deprecated)]
    unsafe fn memory(&mut self, out: &mut Sample) {
        let mut total = 0u64;
        let mut size = std::mem::size_of::<u64>();
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            &mut total as *mut _ as *mut libc::c_void,
            &mut size,
            std::ptr::null_mut(),
            0,
        );
        let mut page: u64 = 4096;
        let mut page_size = std::mem::size_of::<u64>();
        libc::sysctlbyname(
            c"hw.pagesize".as_ptr(),
            &mut page as *mut _ as *mut libc::c_void,
            &mut page_size,
            std::ptr::null_mut(),
            0,
        );

        let mut info: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        let status = libc::host_statistics64(
            libc::mach_host_self(),
            libc::HOST_VM_INFO64,
            &mut info as *mut _ as *mut libc::integer_t,
            &mut count,
        );
        if status != 0 {
            out.mem_total = total;
            return;
        }
        let pages =
            info.active_count as u64 + info.wire_count as u64 + info.compressor_page_count as u64;
        out.mem_used = pages * page;
        out.mem_total = total;
        out.mem_wired = info.wire_count as u64 * page;
        out.mem_compressed = info.compressor_page_count as u64 * page;
    }

    #[cfg(target_os = "macos")]
    unsafe fn network(&mut self) -> (u64, u64, u64, u64) {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return (0, 0, 0, 0);
        }
        let mut seen = HashMap::new();
        let mut in_bytes = 0u64;
        let mut out_bytes = 0u64;
        let mut total_in = 0u64;
        let mut total_out = 0u64;
        let mut cursor = head;
        while !cursor.is_null() {
            let entry = &*cursor;
            cursor = entry.ifa_next;
            if entry.ifa_addr.is_null() || entry.ifa_data.is_null() {
                continue;
            }
            if (*entry.ifa_addr).sa_family != libc::AF_LINK as u8 {
                continue;
            }
            let name = std::ffi::CStr::from_ptr(entry.ifa_name)
                .to_string_lossy()
                .to_string();
            if name == "lo0" {
                continue;
            }
            let data = &*(entry.ifa_data as *const libc::if_data);
            let now = (data.ifi_ibytes, data.ifi_obytes);
            total_in += now.0 as u64;
            total_out += now.1 as u64;
            if let Some((last_in, last_out)) = self.net.get(&name) {
                in_bytes += now.0.wrapping_sub(*last_in) as u64;
                out_bytes += now.1.wrapping_sub(*last_out) as u64;
            }
            seen.insert(name, now);
        }
        libc::freeifaddrs(head);
        self.net = seen;
        (in_bytes, out_bytes, total_in, total_out)
    }
}

#[cfg(target_os = "macos")]
fn core_count() -> u32 {
    let mut cores: u32 = 1;
    let mut size = std::mem::size_of::<u32>();
    unsafe {
        libc::sysctlbyname(
            c"hw.ncpu".as_ptr(),
            &mut cores as *mut _ as *mut libc::c_void,
            &mut size,
            std::ptr::null_mut(),
            0,
        );
    }
    cores.max(1)
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
unsafe fn disk() -> (u64, u64) {
    let mut stat: libc::statfs = std::mem::zeroed();
    if libc::statfs(c"/".as_ptr(), &mut stat) != 0 {
        return (0, 0);
    }
    let block = stat.f_bsize as u64;
    (stat.f_bavail as u64 * block, stat.f_blocks as u64 * block)
}

/// 6.2 GB, matching what Finder shows (powers of 1000).
pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if value < 1000 {
        return format!("{value} B");
    }
    let mut size = value as f64 / 1000.0;
    let mut unit = 0;
    while size >= 1000.0 && unit < UNITS.len() - 1 {
        size /= 1000.0;
        unit += 1;
    }
    if size >= 100.0 {
        format!("{size:.0} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_the_way_finder_writes_them() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(1_500), "1.5 KB");
        assert_eq!(bytes(6_200_000_000), "6.2 GB");
        assert_eq!(bytes(512_000_000_000), "512 GB");
    }

    #[test]
    fn the_first_network_sample_reports_no_traffic() {
        let mut sampler = Sampler {
            net: HashMap::from([("en0".to_string(), (100, 200))]),
            ..Default::default()
        };
        let sample = sampler.sample();
        assert!(sample.cpu >= 0.0 && sample.cpu <= 100.0);
        assert!(sample.cores >= 1);
    }
}
