//! macOS counters for the menu bar. Rates use elapsed time, not the timer interval.
#![cfg(target_os = "macos")]
#![allow(deprecated)] // Darwin Mach bindings in libc

use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::time::Instant;

#[derive(Default, serde::Serialize)]
pub struct Sample {
    pub cpu: f64,
    user: f64,
    system: f64,
    cores: Vec<f64>,
    load: [f64; 3],
    pub ram: f64,
    memory: u64,
    used: u64,
    wired: u64,
    compressed: u64,
    pressure: i32,
    swap: Option<u64>,
    pub disk: f64,
    capacity: u64,
    free: u64,
    io: Option<[u64; 2]>,
    read: u64,
    write: u64,
    pub download: u64,
    pub upload: u64,
    received: u64,
    sent: u64,
    interfaces: Vec<String>,
}

#[derive(Default)]
pub struct Sampler {
    time: Option<Instant>,
    cpu: Vec<[u32; 4]>,
    net: HashMap<u32, [u64; 2]>,
    io: Option<[u64; 2]>,
}

unsafe extern "C" {
    fn tidy_disk_bytes(read: *mut u64, written: *mut u64) -> bool;
    fn tidy_link_bytes(index: u32, rx: *mut u64, tx: *mut u64, active: *mut bool) -> bool;
    fn mach_port_deallocate(task: libc::mach_port_t, port: libc::mach_port_t) -> i32;
}

fn percent(part: u64, total: u64) -> f64 {
    100.0 * part.min(total) as f64 / total.max(1) as f64
}

pub fn rate(now: u64, last: u64, seconds: f64) -> u64 {
    if seconds <= 0.0 || seconds > 5.0 {
        return 0;
    }
    (now.saturating_sub(last) as f64 / seconds).round() as u64
}

impl Sampler {
    pub fn sample(&mut self) -> Sample {
        let now = Instant::now();
        let dt = self
            .time
            .replace(now)
            .map_or(0.0, |t| (now - t).as_secs_f64());
        let mut s = Sample::default();
        unsafe {
            let host = libc::mach_host_self();
            self.cpu(host, &mut s);
            memory(host, &mut s);
            mach_port_deallocate(libc::mach_task_self(), host);
            libc::getloadavg(s.load.as_mut_ptr(), 3);
            let mut stat: libc::statfs = zeroed();
            if libc::statfs(c"/".as_ptr(), &mut stat) == 0 {
                s.capacity = stat.f_blocks * stat.f_bsize as u64;
                s.free = stat.f_bavail * stat.f_bsize as u64;
                s.disk = percent(s.capacity.saturating_sub(s.free), s.capacity);
            }
            let (mut read, mut write) = (0, 0);
            if tidy_disk_bytes(&mut read, &mut write) {
                s.io = Some([read, write]);
                if let Some([r, w]) = self.io {
                    s.read = rate(read, r, dt);
                    s.write = rate(write, w, dt);
                }
            }
            self.io = s.io;
            self.network(&mut s, dt);
        }
        s
    }

    unsafe fn cpu(&mut self, host: libc::host_t, s: &mut Sample) {
        let (mut count, mut data, mut words) = (0, null_mut(), 0);
        if libc::host_processor_info(
            host,
            libc::PROCESSOR_CPU_LOAD_INFO,
            &mut count,
            &mut data,
            &mut words,
        ) != 0
            || data.is_null()
        {
            return;
        }
        let ticks =
            std::slice::from_raw_parts(data.cast::<[u32; 4]>(), (words / 4).min(count) as usize);
        self.cpu_delta(ticks, s);
        libc::vm_deallocate(
            libc::mach_task_self(),
            data as usize,
            words as usize * size_of::<i32>(),
        );
    }

    fn cpu_delta(&mut self, ticks: &[[u32; 4]], s: &mut Sample) {
        let (mut user, mut system, mut total) = (0, 0, 0);
        for (i, tick) in ticks.iter().enumerate() {
            let last = self.cpu.get(i).unwrap_or(tick);
            let [u, sys, idle, nice] =
                std::array::from_fn(|j| tick[j].wrapping_sub(last[j]) as u64);
            let busy = u + sys + nice;
            s.cores.push(percent(busy, busy + idle));
            user += u + nice;
            system += sys;
            total += busy + idle;
        }
        self.cpu.clear();
        self.cpu.extend_from_slice(ticks);
        s.user = percent(user, total);
        s.system = percent(system, total);
        s.cpu = percent(user + system, total);
    }

    // The route table can return truncated counters even for NET_RT_IFLIST2.
    unsafe fn network(&mut self, s: &mut Sample, dt: f64) {
        let interfaces = libc::if_nameindex();
        let mut current = HashMap::new();
        if interfaces.is_null() {
            self.net.clear();
            return;
        }
        let mut it = interfaces;
        while !(*it).if_name.is_null() {
            let index = (*it).if_index;
            let name = std::ffi::CStr::from_ptr((*it).if_name).to_string_lossy();
            it = it.add(1);
            // Count physical links once, without also counting VPN tunnels and bridges.
            if !name.starts_with("en") && !name.starts_with("pdp_ip") {
                continue;
            }
            let (mut rx, mut tx, mut active) = (0, 0, false);
            if !tidy_link_bytes(index, &mut rx, &mut tx, &mut active) {
                continue;
            }
            s.received += rx;
            s.sent += tx;
            if active && rx + tx > 0 {
                s.interfaces.push(name.into_owned());
            }
            if let Some(&[old_rx, old_tx]) = self.net.get(&index) {
                s.download += rate(rx, old_rx, dt);
                s.upload += rate(tx, old_tx, dt);
            }
            current.insert(index, [rx, tx]);
        }
        libc::if_freenameindex(interfaces);
        self.net = current;
    }
}

unsafe fn memory(host: libc::host_t, s: &mut Sample) {
    let mut size = size_of::<u64>();
    libc::sysctlbyname(
        c"hw.memsize".as_ptr(),
        (&raw mut s.memory).cast(),
        &mut size,
        null_mut(),
        0,
    );
    let mut vm: libc::vm_statistics64 = zeroed();
    let mut count = libc::HOST_VM_INFO64_COUNT;
    if libc::host_statistics64(host, libc::HOST_VM_INFO64, (&raw mut vm).cast(), &mut count) == 0 {
        let page = libc::sysconf(libc::_SC_PAGESIZE).max(0) as u64;
        s.wired = vm.wire_count as u64 * page;
        s.compressed = vm.compressor_page_count as u64 * page;
        let app = vm.internal_page_count.saturating_sub(vm.purgeable_count) as u64 * page;
        s.used = (app + s.wired + s.compressed).min(s.memory);
        s.ram = percent(s.used, s.memory);
    }
    size = size_of::<i32>();
    libc::sysctlbyname(
        c"kern.memorystatus_vm_pressure_level".as_ptr(),
        (&raw mut s.pressure).cast(),
        &mut size,
        null_mut(),
        0,
    );
    let mut swap: libc::xsw_usage = zeroed();
    size = size_of::<libc::xsw_usage>();
    if libc::sysctlbyname(
        c"vm.swapusage".as_ptr(),
        (&raw mut swap).cast(),
        &mut size,
        null_mut(),
        0,
    ) == 0
    {
        s.swap = Some(swap.xsu_used);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an active physical interface and netstat"]
    fn interface_totals_include_full_link_counters() {
        let output = std::process::Command::new("/usr/sbin/netstat")
            .arg("-ibn")
            .output()
            .unwrap();
        let mut rx = 0u64;
        let mut tx = 0u64;
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let cols: Vec<_> = line.split_whitespace().collect();
            if cols.len() > 9 && cols[0].starts_with("en") && cols[2].starts_with("<Link") {
                rx += cols[6].parse::<u64>().unwrap();
                tx += cols[9].parse::<u64>().unwrap();
            }
        }
        let s = Sampler::default().sample();
        assert!(
            rx > 0 && s.received >= rx && s.sent >= tx,
            "{} / {} expected at least {rx} / {tx}",
            s.received,
            s.sent
        );
    }

    #[test]
    fn rates_handle_delays_sleep_and_reset() {
        assert_eq!(rate(4_000, 1_000, 1.5), 2_000);
        assert_eq!(rate(500, 5_000, 1.0), 0);
        assert_eq!(rate(500, 0, 600.0), 0);
    }

    #[test]
    fn per_core_wrap_preserves_cpu_split() {
        let mut sampler = Sampler {
            cpu: vec![[u32::MAX - 1, 10, 1, 0], [0; 4]],
            ..Default::default()
        };
        let mut s = Sample::default();
        sampler.cpu_delta(&[[0, 11, 7, 1], [0, 0, 10, 0]], &mut s);
        assert_eq!(s.cores, [40.0, 0.0]);
        assert_eq!((s.cpu, s.user, s.system), (20.0, 15.0, 5.0));
    }

    #[test]
    fn first_sample_has_capacity_but_no_traffic_spike() {
        let s = Sampler::default().sample();
        assert!(s.capacity >= s.free && s.capacity > 0);
        assert!(s.memory >= s.used && s.used > 0);
        assert!(!s.cores.is_empty());
        assert_eq!((s.download, s.upload, s.read, s.write), (0, 0, 0, 0));
    }
}
