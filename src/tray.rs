//! The optional menu bar item. It is off by default: Tidy stays a window until
//! someone asks for a monitor that survives closing it.

use crate::metrics::{bytes, Sampler};
use tray_icon::menu::{accelerator::Accelerator, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub enum Action {
    Open,
    Scan,
    Update,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    cpu: MenuItem,
    mem: MenuItem,
    disk: MenuItem,
    net: MenuItem,
    sampler: Sampler,
}

impl Tray {
    pub fn new() -> Option<Tray> {
        let cpu = MenuItem::with_id("cpu", "CPU —", false, None::<Accelerator>);
        let mem = MenuItem::with_id("mem", "Memory —", false, None::<Accelerator>);
        let disk = MenuItem::with_id("disk", "Disk —", false, None::<Accelerator>);
        let net = MenuItem::with_id("net", "Network —", false, None::<Accelerator>);
        let open = MenuItem::with_id("open", "Open Tidy", true, None::<Accelerator>);
        let scan = MenuItem::with_id("scan", "Scan junk", true, None::<Accelerator>);
        let update = MenuItem::with_id("update", "Check for updates", true, None::<Accelerator>);
        let quit = MenuItem::with_id("quit", "Quit Tidy", true, None::<Accelerator>);
        let menu = Menu::new();
        menu.append_items(&[
            &cpu,
            &mem,
            &disk,
            &net,
            &PredefinedMenuItem::separator(),
            &open,
            &scan,
            &update,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .ok()?;

        let icon = TrayIconBuilder::new()
            .with_icon_templated(sparkle(32)?)
            .with_tooltip("Tidy")
            .with_title("Tidy")
            .with_menu(Box::new(menu))
            .with_autosave_name("fit.tidy.tray")
            .build()
            .ok()?;

        Some(Tray {
            icon,
            cpu,
            mem,
            disk,
            net,
            sampler: Sampler::default(),
        })
    }

    /// Reads the counters, updates the menu and returns the title to show next
    /// to the icon.
    pub fn tick(&mut self) -> String {
        let sample = self.sampler.sample();
        self.cpu.set_text(format!("CPU  {:.0}%", sample.cpu));
        self.mem.set_text(format!(
            "Memory  {} of {}",
            bytes(sample.mem_used),
            bytes(sample.mem_total)
        ));
        self.disk
            .set_text(format!("Disk  {} free", bytes(sample.disk_free)));
        self.net.set_text(format!(
            "Network  ↓{}/s  ↑{}/s",
            bytes(sample.net_in),
            bytes(sample.net_out)
        ));
        let title = format!("{:.0}%  {}", sample.cpu, bytes(sample.mem_used));
        self.icon.set_title(Some(title.clone()));
        title
    }

    pub fn action(event: &MenuEvent) -> Option<Action> {
        match event.id().0.as_str() {
            "open" => Some(Action::Open),
            "scan" => Some(Action::Scan),
            "update" => Some(Action::Update),
            "quit" => Some(Action::Quit),
            _ => None,
        }
    }
}

/// A four point star, drawn as a template image: macOS recolours it for light
/// and dark menu bars, so only the alpha channel matters.
fn sparkle(size: u32) -> Option<Icon> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let centre = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = ((x as f32 - centre) / centre).abs();
            let dy = ((y as f32 - centre) / centre).abs();
            let distance = dx.sqrt() + dy.sqrt();
            let coverage = ((1.04 - distance) * 10.0).clamp(0.0, 1.0);
            let index = ((y * size + x) * 4) as usize;
            rgba[index] = 0;
            rgba[index + 1] = 0;
            rgba[index + 2] = 0;
            rgba[index + 3] = (coverage * 255.0) as u8;
        }
    }
    Icon::from_rgba(rgba, size, size).ok()
}
