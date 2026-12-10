//! A drive's SMART panel (the pool health screen): what `smartctl -i -H -A -l selftest`
//! prints, read into the few values the screen shows. smartctl needs root, so the text comes
//! from the root helper (`zmag-smart`); this file only reads it. ATA, NVMe and SAS drives
//! word their output differently; all three are read. A SAS drive reports grown defects
//! (shown as reallocated) and has no pending-sector count.

/// What the SMART panel shows; a value smartctl did not print stays empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Smart {
    pub model: String,
    /// `PASSED`, `FAILED!`, …, with the pre-fail note when an attribute is failing now.
    pub health: String,
    pub temperature: String,
    pub power_on_hours: String,
    pub reallocated: String,
    pub pending: String,
    pub last_self_test: String,
}

/// The raw value of an ATA attribute row (`  5 Reallocated_Sector_Ct 0x0033 … - 288`).
fn attribute(line: &str, name: &str) -> Option<String> {
    let f: Vec<&str> = line.split_whitespace().collect();
    if f.get(1) != Some(&name) || f.len() < 10 {
        return None;
    }
    f.get(9).map(|v| v.to_string())
}

/// The value after `key:` on a line (`Device Model:     ST4000VN006`).
fn after(line: &str, key: &str) -> Option<String> {
    line.trim_start().strip_prefix(key).map(|v| v.trim().to_string())
}

/// What a SAS drive says in its own words (`Vendor:` / `Product:`, `Current Drive
/// Temperature:`, `Accumulated power on time, hours:minutes`, `Elements in grown defect
/// list:`). Returns true when the line was one of them.
fn sas_line(line: &str, s: &mut Smart, vendor: &mut String) -> bool {
    if let Some(v) = after(line, "Vendor:") {
        *vendor = v;
    } else if let Some(v) = after(line, "Product:") {
        s.model = if vendor.is_empty() { v } else { format!("{vendor} {v}") };
    } else if let Some(v) = after(line, "Current Drive Temperature:") {
        s.temperature = v.split_whitespace().next().map_or(v.clone(), |t| format!("{t} C"));
    } else if let Some(v) = after(line, "Accumulated power on time, hours:minutes") {
        s.power_on_hours = v.split(':').next().unwrap_or("").trim().to_string();
    } else if let Some(v) = after(line, "Elements in grown defect list:") {
        s.reallocated = format!("{v} (grown defects)");
        s.pending = "none on SAS".into();
    } else {
        return false;
    }
    true
}

/// The newest self-test (`# 1`): its description and status, before the remaining-percent
/// column (ATA) or the segment number (SAS: `-` or a number).
fn last_test(rest: &str) -> String {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let end = words
        .iter()
        .position(|w| w.ends_with('%'))
        .or_else(|| {
            words.iter().skip(2).position(|w| *w == "-" || w.bytes().all(|c| c.is_ascii_digit())).map(|i| i + 2)
        })
        .unwrap_or(words.len());
    words[..end].join(" ")
}

pub fn parse(text: &str) -> Smart {
    let mut s = Smart::default();
    let mut failing_now = false;
    let mut vendor = String::new();
    for line in text.lines() {
        if sas_line(line, &mut s, &mut vendor) {
            continue;
        }
        if let Some(v) = after(line, "Device Model:").or_else(|| after(line, "Model Number:")) {
            s.model = v;
        } else if let Some(v) = after(line, "SMART overall-health self-assessment test result:")
            .or_else(|| after(line, "SMART Health Status:"))
        {
            s.health = v;
        } else if let Some(v) = after(line, "Temperature:") {
            s.temperature = v.replace(" Celsius", " C");
        } else if let Some(v) = after(line, "Power On Hours:") {
            s.power_on_hours = v.replace(',', " ");
        } else if line.contains("FAILING_NOW") {
            failing_now = true;
        }
        if let Some(v) = attribute(line, "Temperature_Celsius").or_else(|| attribute(line, "Airflow_Temperature_Cel")) {
            if s.temperature.is_empty() {
                s.temperature = format!("{v} C");
            }
        }
        if let Some(v) = attribute(line, "Power_On_Hours") {
            s.power_on_hours = v;
        }
        if let Some(v) = attribute(line, "Reallocated_Sector_Ct") {
            s.reallocated = v;
        }
        if let Some(v) = attribute(line, "Current_Pending_Sector") {
            s.pending = v;
        }
        if let Some(rest) = line.strip_prefix("# 1 ") {
            s.last_self_test = last_test(rest);
        }
    }
    if failing_now && !s.health.is_empty() {
        s.health = format!("{} (an attribute is failing now)", s.health);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATA: &str = "smartctl 7.4 2023-08-01 r5530 [x86_64-linux-6.8.0] (local build)
=== START OF INFORMATION SECTION ===
Model Family:     Seagate IronWolf
Device Model:     ST4000VN006-3CW104
Serial Number:    ZW60XXXX

=== START OF READ SMART DATA SECTION ===
SMART overall-health self-assessment test result: FAILED!
Drive failure expected in less than 24 hours. SAVE ALL DATA.

ID# ATTRIBUTE_NAME          FLAG     VALUE WORST THRESH TYPE      UPDATED  WHEN_FAILED RAW_VALUE
  5 Reallocated_Sector_Ct   0x0033   001   001   010    Pre-fail  Always   FAILING_NOW 288
  9 Power_On_Hours          0x0032   065   065   000    Old_age   Always       -       31402
194 Temperature_Celsius     0x0022   041   050   000    Old_age   Always       -       41 (Min/Max 18/52)
197 Current_Pending_Sector  0x0012   100   100   000    Old_age   Always       -       16

SMART Self-test log structure revision number 1
Num  Test_Description    Status                  Remaining  LifeTime(hours)  LBA_of_first_error
# 1  Short offline       Completed: read failure       90%     31400         123456
# 2  Short offline       Completed without error       00%     31000         -
";

    #[test]
    fn an_ata_drive_with_a_failing_attribute() {
        let s = parse(ATA);
        assert_eq!(s.model, "ST4000VN006-3CW104");
        assert_eq!(s.health, "FAILED! (an attribute is failing now)");
        assert_eq!((s.temperature.as_str(), s.power_on_hours.as_str()), ("41 C", "31402"));
        assert_eq!((s.reallocated.as_str(), s.pending.as_str()), ("288", "16"));
        assert_eq!(s.last_self_test, "Short offline Completed: read failure");
    }

    /// `smartctl -i -H -A -l selftest` of a SAS drive (the HGST on elever, in smartctl's SAS wording).
    const SAS: &str = "smartctl 7.4 2023-08-01 r5530 [x86_64-linux-6.8.0] (local build)
=== START OF INFORMATION SECTION ===
Vendor:               HGST
Product:              HUS724030ALS640
Revision:             A1C4
User Capacity:        3,000,592,982,016 bytes [3.00 TB]
Transport protocol:   SAS (SPL-4)

=== START OF READ SMART DATA SECTION ===
SMART Health Status: OK

Current Drive Temperature:     36 C
Drive Trip Temperature:        85 C

Accumulated power on time, hours:minutes 46511:24
Manufactured in week 30 of year 2014
Elements in grown defect list: 3

SMART Self-test log
Num  Test              Status                 segment  LifeTime  LBA_first_err [SK ASC ASQ]
     Description                              number   (hours)
# 1  Background short  Completed                   -     508                 - [-   -    -]
";

    #[test]
    fn a_sas_drive_in_its_own_words() {
        let s = parse(SAS);
        assert_eq!(s.model, "HGST HUS724030ALS640");
        assert_eq!((s.health.as_str(), s.temperature.as_str(), s.power_on_hours.as_str()), ("OK", "36 C", "46511"));
        assert_eq!((s.reallocated.as_str(), s.pending.as_str()), ("3 (grown defects)", "none on SAS"));
        assert_eq!(s.last_self_test, "Background short Completed");
        // A failed SAS test keeps its status words up to the segment number.
        let failed = " Background long   Failed in segment -->       3     512  12345 [0x3 0x11 0x0]";
        assert_eq!(last_test(failed), "Background long Failed in segment -->");
    }

    #[test]
    fn an_nvme_drive() {
        let t = "Model Number:                       Samsung SSD 990 PRO 2TB\n\
SMART overall-health self-assessment test result: PASSED\n\
Temperature:                        38 Celsius\nPower On Hours:                     1,234\n";
        let s = parse(t);
        assert_eq!(s.model, "Samsung SSD 990 PRO 2TB");
        assert_eq!((s.health.as_str(), s.temperature.as_str(), s.power_on_hours.as_str()), ("PASSED", "38 C", "1 234"));
        assert!(s.reallocated.is_empty() && s.last_self_test.is_empty());
    }
}
