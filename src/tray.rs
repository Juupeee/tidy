//! The optional menu bar monitor. It is off by default: Tidy stays a window
//! until someone asks for a monitor that survives closing it.
//!
//! Four status items, one per number, each with the caption above the value the
//! way Stats does it. Clicking one opens its own detail rows, then the same four
//! actions every item shares.

use crate::metrics::{bytes, Sampler};
use tray_icon::menu::{accelerator::Accelerator, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

pub enum Action {
    Open,
    Scan,
    Update,
    Quit,
}

struct Panel {
    icon: TrayIcon,
    details: Vec<MenuItem>,
}

pub struct Tray {
    panels: Vec<Panel>,
    sampler: Sampler,
}

impl Tray {
    pub fn new() -> Result<Tray, String> {
        // macOS inserts a new status item to the left of the previous one, so
        // build from right to left to end up with CPU, RAM, SSD, network.
        let mut panels = Vec::with_capacity(4);
        for caption in ["NET", "SSD", "RAM", "CPU"] {
            let first = MenuItem::with_id(format!("{caption}-1"), "", false, None::<Accelerator>);
            let second = MenuItem::with_id(format!("{caption}-2"), "", false, None::<Accelerator>);
            let open = MenuItem::with_id("open", "Open Tidy", true, None::<Accelerator>);
            let scan = MenuItem::with_id("scan", "Scan junk", true, None::<Accelerator>);
            let update =
                MenuItem::with_id("update", "Check for updates", true, None::<Accelerator>);
            let quit = MenuItem::with_id("quit", "Quit Tidy", true, None::<Accelerator>);
            let menu = Menu::new();
            menu.append_items(&[
                &first,
                &second,
                &PredefinedMenuItem::separator(),
                &open,
                &scan,
                &update,
                &PredefinedMenuItem::separator(),
                &quit,
            ])
            .map_err(|e| format!("menu for {caption}: {e}"))?;
            let icon = TrayIconBuilder::new()
                .with_title(caption)
                .with_menu(Box::new(menu))
                .build()
                .map_err(|e| format!("tray item {caption}: {e}"))?;
            panels.push(Panel {
                icon,
                details: vec![first, second],
            });
        }
        let mut tray = Tray {
            panels,
            sampler: Sampler::default(),
        };
        tray.tick();
        Ok(tray)
    }

    /// Reads the counters and redraws all four items.
    pub fn tick(&mut self) -> String {
        let sample = self.sampler.sample();
        let mem_pct = percent(sample.mem_used, sample.mem_total);
        let disk_pct = percent(sample.disk_total - sample.disk_free, sample.disk_total);

        // panels are NET, SSD, RAM, CPU so the menu bar reads left to right.
        set(&self.panels[3].icon, "CPU", &format!("{:.0}%", sample.cpu));
        set(&self.panels[2].icon, "RAM", &format!("{mem_pct:.0}%"));
        set(&self.panels[1].icon, "SSD", &format!("{disk_pct:.0}%"));
        set(
            &self.panels[0].icon,
            &format!("↑{}", compact(sample.net_out)),
            &format!("↓{}", compact(sample.net_in)),
        );

        set_details(
            &self.panels[3],
            &[
                format!(
                    "User {:.0}%  system {:.0}% on {} cores",
                    sample.cpu_user, sample.cpu_sys, sample.cores
                ),
                format!(
                    "Load {:.2}  {:.2}  {:.2}",
                    sample.load[0], sample.load[1], sample.load[2]
                ),
            ],
        );
        set_details(
            &self.panels[2],
            &[
                format!(
                    "{} of {} used",
                    bytes(sample.mem_used),
                    bytes(sample.mem_total)
                ),
                format!(
                    "Wired {}  compressed {}",
                    bytes(sample.mem_wired),
                    bytes(sample.mem_compressed)
                ),
            ],
        );
        set_details(
            &self.panels[1],
            &[
                format!("{} free", bytes(sample.disk_free)),
                format!("{}% of {} used", disk_pct, bytes(sample.disk_total)),
            ],
        );
        set_details(
            &self.panels[0],
            &[
                format!("↓{}/s  ↑{}/s", bytes(sample.net_in), bytes(sample.net_out)),
                format!(
                    "Since boot ↓{}  ↑{}",
                    bytes(sample.net_total_in),
                    bytes(sample.net_total_out)
                ),
            ],
        );

        format!("{:.0}%", sample.cpu)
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

fn set_details(panel: &Panel, lines: &[String; 2]) {
    for (item, line) in panel.details.iter().zip(lines) {
        item.set_text(line);
    }
}

fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64 * 100.0
    }
}

fn set(item: &TrayIcon, caption: &str, value: &str) {
    #[cfg(target_os = "macos")]
    if let Some(title) = stack(caption, value) {
        item.set_attributed_title(Some(&title));
        return;
    }
    item.set_title(Some(format!("{caption} {value}")));
}

/// Caption in small grey type above the value, both monospaced and centred so
/// two lines of different length do not drift apart.
#[cfg(target_os = "macos")]
fn stack(
    top: &str,
    bottom: &str,
) -> Option<objc2::rc::Retained<objc2_foundation::NSMutableAttributedString>> {
    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
        NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSTextAlignment,
    };
    use objc2_foundation::{NSMutableAttributedString, NSRange, NSString};

    let text = format!("{top}\n{bottom}");
    let plain = NSString::from_str(&text);
    let string =
        NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &plain);
    let length = text.chars().count();
    let top_len = top.chars().count();

    // NSFontWeightRegular is an extern static 0.0; the constant avoids the
    // unsafe read for one number that never changes.
    const REGULAR: f64 = 0.0;
    let top_font = NSFont::monospacedSystemFontOfSize_weight(8.5, REGULAR);
    let bottom_font = NSFont::monospacedSystemFontOfSize_weight(10.5, REGULAR);
    let style = NSMutableParagraphStyle::new();
    style.setAlignment(NSTextAlignment::Center);
    style.setMinimumLineHeight(10.0);
    style.setMaximumLineHeight(10.0);

    unsafe {
        string.addAttribute_value_range(NSFontAttributeName, &top_font, NSRange::new(0, top_len));
        string.addAttribute_value_range(
            NSFontAttributeName,
            &bottom_font,
            NSRange::new(top_len + 1, length - top_len - 1),
        );
        string.addAttribute_value_range(
            NSForegroundColorAttributeName,
            &NSColor::secondaryLabelColor(),
            NSRange::new(0, top_len),
        );
        string.addAttribute_value_range(
            NSParagraphStyleAttributeName,
            &style,
            NSRange::new(0, length),
        );
    }
    Some(string)
}

/// Menu bar units have no room for a second letter: 1.2M, 25K, 512B.
fn compact(value: u64) -> String {
    const UNITS: [&str; 4] = ["B", "K", "M", "G"];
    if value < 1000 {
        return format!("{value}B");
    }
    let mut size = value as f64 / 1000.0;
    let mut unit = 1;
    while size >= 1000.0 && unit < UNITS.len() - 1 {
        size /= 1000.0;
        unit += 1;
    }
    if size >= 100.0 {
        format!("{size:.0}{}", UNITS[unit])
    } else {
        format!("{size:.1}{}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_bar_units_stay_short() {
        assert_eq!(compact(0), "0B");
        assert_eq!(compact(999), "999B");
        assert_eq!(compact(1_500), "1.5K");
        assert_eq!(compact(1_200_000), "1.2M");
        assert_eq!(compact(25_000), "25.0K");
    }

    #[test]
    fn a_zero_total_is_not_a_division_by_zero() {
        assert_eq!(percent(0, 0), 0.0);
        assert_eq!(percent(5, 10), 50.0);
    }
}
