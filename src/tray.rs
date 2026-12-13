//! The event loop owns the monitor and its native views on the main thread.
use crate::metrics::{rate, Sampler};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Instant;

pub enum Action {
    Open,
    Scan,
    Update,
    Quit,
}

unsafe extern "C" {
    fn tidy_tray_new() -> *mut c_void;
    fn tidy_tray_drop(tray: *mut c_void);
    fn tidy_tray_action(tray: *mut c_void) -> i32;
    fn tidy_tray_panel(tray: *mut c_void) -> i32;
    fn tidy_tray_update(tray: *mut c_void, json: *const u8, len: usize);
}

pub struct Tray {
    native: *mut c_void,
    sampler: Sampler,
    processes: Processes,
}

impl Tray {
    pub fn new() -> Result<Self, String> {
        let native = unsafe { tidy_tray_new() };
        if native.is_null() {
            return Err("Could not create menu bar items".into());
        }
        let mut tray = Self {
            native,
            sampler: Sampler::default(),
            processes: Processes::default(),
        };
        tray.tick();
        Ok(tray)
    }

    pub fn tick(&mut self) {
        let sample = self.sampler.sample();
        let panel = unsafe { tidy_tray_panel(self.native) };
        let mut data = serde_json::to_value(&sample).unwrap();
        data["panel"] = panel.into();
        data["up"] = compact(sample.upload).into();
        data["down"] = compact(sample.download).into();
        data["processes"] = self.processes.top(panel);
        let bytes = serde_json::to_vec(&data).unwrap();
        // AppKit copies the snapshot before returning.
        unsafe { tidy_tray_update(self.native, bytes.as_ptr(), bytes.len()) };
    }

    pub fn action(&self) -> Option<Action> {
        match unsafe { tidy_tray_action(self.native) } {
            1 => Some(Action::Open),
            2 => Some(Action::Scan),
            3 => Some(Action::Update),
            4 => Some(Action::Quit),
            _ => None,
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe { tidy_tray_drop(self.native) };
    }
}

fn compact(value: u64) -> String {
    let mut size = value as f64;
    for unit in ['B', 'K', 'M', 'G', 'T', 'P', 'E'] {
        if size < 999.5 {
            return if unit != 'B' && size < 9.95 {
                format!("{size:.1}{unit}")
            } else {
                format!("{size:.0}{unit}")
            };
        }
        size /= 1000.0;
    }
    unreachable!()
}

#[derive(Default)]
struct Processes {
    previous: HashMap<(i32, u64), u64>,
    last: Option<Instant>,
    panel: i32,
    network: Option<std::thread::JoinHandle<Vec<NetworkRow>>>,
    rows: Value,
}

impl Processes {
    #[allow(deprecated)]
    fn top(&mut self, panel: i32) -> Value {
        if self.panel != panel {
            *self = Self {
                panel,
                ..Default::default()
            };
        }
        if panel == 0 {
            return Value::Null;
        }
        if panel == 4 {
            if self.network.as_ref().is_some_and(|job| job.is_finished()) {
                let job = self.network.take().unwrap();
                self.rows = json!(job.join().unwrap_or_default());
            }
            if self.network.is_none() {
                self.network = Some(std::thread::spawn(network_processes));
            }
            return self.rows.clone();
        }
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0.0, |t| (now - t).as_secs_f64());
        let mut current = HashMap::new();
        let mut ranked = Vec::new();
        unsafe {
            let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
            let mut pids = vec![0i32; count.max(0) as usize + 64];
            let len = libc::proc_listallpids(
                pids.as_mut_ptr().cast(),
                std::mem::size_of_val(&pids[..]) as i32,
            );
            let mut scale = libc::mach_timebase_info { numer: 1, denom: 1 };
            libc::mach_timebase_info(&mut scale);
            for pid in pids.into_iter().take(len.max(0) as usize) {
                let mut r: libc::rusage_info_v2 = std::mem::zeroed();
                if libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, (&raw mut r).cast()) != 0 {
                    continue;
                }
                let key = (pid, r.ri_proc_start_abstime);
                let counter = match panel {
                    1 => r.ri_user_time + r.ri_system_time,
                    2 => r.ri_phys_footprint,
                    _ => r.ri_diskio_bytesread + r.ri_diskio_byteswritten,
                };
                current.insert(key, counter);
                let delta = rate(counter, *self.previous.get(&key).unwrap_or(&counter), dt);
                let usage = match panel {
                    1 => delta as f64 * scale.numer as f64 / scale.denom as f64 / 10_000_000.0,
                    2 => counter as f64,
                    _ => delta as f64,
                };
                if usage > 0.0 {
                    ranked.push((pid, usage));
                }
            }
        }
        self.previous = current;
        if dt == 0.0 && panel != 2 {
            return Value::Null;
        }
        ranked.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
        Value::Array(
            ranked
                .into_iter()
                .take(6)
                .filter_map(|(pid, usage)| {
                    let mut name = [0u8; 256];
                    let n = unsafe {
                        libc::proc_name(pid, name.as_mut_ptr().cast(), name.len() as u32)
                    };
                    (n > 0)
                        .then(|| json!([String::from_utf8_lossy(&name[..n as usize]), usage, pid]))
                })
                .collect(),
        )
    }
}

// Two local snapshots. Numeric mode prevents DNS lookups, and the worker exits on its own.
type NetworkRow = (String, u64, u64, i32);

fn network_processes() -> Vec<NetworkRow> {
    let Ok(out) = std::process::Command::new("/usr/bin/nettop")
        .args([
            "-n",
            "-P",
            "-L",
            "2",
            "-d",
            "-J",
            "bytes_in,bytes_out",
            "-x",
        ])
        .output()
    else {
        return vec![];
    };
    parse_network(&String::from_utf8_lossy(&out.stdout))
}

fn parse_network(csv: &str) -> Vec<NetworkRow> {
    let mut rows = Vec::new();
    let Some(delta) = csv.split(",bytes_in,bytes_out,").nth(2) else {
        return rows;
    };
    for line in delta.lines() {
        let mut cols = line.trim_end_matches(',').rsplitn(3, ',');
        let (Some(tx), Some(rx), Some(process)) = (cols.next(), cols.next(), cols.next()) else {
            continue;
        };
        let (Ok(tx), Ok(rx)) = (tx.parse::<u64>(), rx.parse::<u64>()) else {
            continue;
        };
        if tx + rx > 0 {
            let Some((name, pid)) = process.rsplit_once('.') else {
                continue;
            };
            rows.push((name.to_string(), tx, rx, pid.parse().unwrap_or(0)));
        }
    }
    rows.sort_unstable_by_key(|(_, tx, rx, _)| std::cmp::Reverse(tx + rx));
    rows.truncate(6);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_numbers_fit_four_cells_even_when_rounding_up() {
        assert_eq!(compact(999_999), "1.0M");
        assert_eq!(compact(99_999), "100K");
        assert_eq!(compact(25_000), "25K");
    }

    #[test]
    fn menu_bar_units_stay_short() {
        assert_eq!(compact(0), "0B");
        assert_eq!(compact(999), "999B");
        assert_eq!(compact(1_500), "1.5K");
        assert_eq!(compact(1_200_000), "1.2M");
    }

    #[test]
    fn network_processes_exclude_baseline_and_keep_upload_first() {
        let csv = ",bytes_in,bytes_out,\nOld.1,9000,7000,\n,bytes_in,bytes_out,\nA.2,0,0,\nB.app.3,50,100,\n";
        assert_eq!(parse_network(csv), [("B.app".to_string(), 100, 50, 3)]);
        assert!(parse_network(",bytes_in,bytes_out,\nOld.1,9000,7000,\n").is_empty());
    }
}
