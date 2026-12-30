//! A mag's name as a screen shows it (PLAN.md D65): `27 Nov 2026 · Lions At Home · FX6 ·
//! Mag 03`. Worked out from the display name of files and catalogue (`names`, D2), so what is
//! stored, printed and sent keeps one form. In a list the same parts stand in columns.

use crate::util::cut;

/// The width of a list's columns after the project's: a space, the camera, a space, the
/// number (`Mag100` fits).
const CAMERA_W: usize = 6;
const NUMBER_W: usize = 3;
/// `27 Nov 2026` and the space after it.
const DAY_W: usize = 12;
/// The least a project's column has before the day gives way.
const PROJECT_LEAST: usize = 9;

struct Parts<'a> {
    day: String,
    project: String,
    camera: &'a str,
    /// `03`; `new` until serve has committed the mag.
    number: String,
}

/// The parts of `2026_11_27_Lions_At_Home_FX6_Mag03`; `None` for a name of another shape (a
/// mag's folder, a clip's name).
fn parts(name: &str) -> Option<Parts<'_>> {
    let mut back = name.rsplitn(3, '_');
    let (mag, camera, rest) = (back.next()?, back.next()?, back.next()?);
    let (day, project) = (rest.get(..10)?, rest.get(10..)?.strip_prefix('_')?);
    let iso = day.replace('_', "-");
    crate::time::parse_date(&iso)?;
    Some(Parts {
        day: crate::time::day_text(&iso),
        project: match project {
            // Forgejo issue 81: the stored word and a screen's.
            crate::projects::store::UNASSIGNED_NAME => "Unsorted".into(),
            named => named.replace('_', " "),
        },
        camera,
        number: mag.strip_prefix("Mag")?.to_lowercase(),
    })
}

/// The whole name; a name of another shape as it is.
pub fn on_screen(name: &str) -> String {
    parts(name)
        .map_or_else(|| name.to_string(), |p| format!("{} · {} · {} · Mag {}", p.day, p.project, p.camera, p.number))
}

/// The name in `w` cells. A project and the number in it tell mags apart, the shoot day
/// least, so the day goes first, then the camera; then the project is cut at its end:
/// `Lions At… · Mag 03`.
pub fn fitted(name: &str, w: usize) -> String {
    let Some(p) = parts(name) else { return cut_middle(name, w) };
    let whole = on_screen(name);
    let fits = |s: &String| s.chars().count() <= w;
    let without_day = format!("{} · {} · Mag {}", p.project, p.camera, p.number);
    let shorter = [whole, without_day].into_iter().find(fits);
    shorter.unwrap_or_else(|| {
        let tail = format!(" · Mag {}", p.number);
        match w.checked_sub(tail.chars().count()) {
            Some(room) if room > 1 => format!("{}{tail}", cut(&p.project, room)),
            _ => cut(&format!("Mag {}", p.number), w),
        }
    })
}

/// The name inside its project, the project in context (D1): `27 Nov 2026 · FX6 · Mag 03`,
/// with spaces alone where it is tight, then without the word. The number stays whole, the
/// camera is cut last.
pub fn in_project(name: &str, w: usize) -> String {
    let Some(p) = parts(name) else { return cut_middle(name, w) };
    let wide = format!("{} · {} · Mag {}", p.day, p.camera, p.number);
    if wide.chars().count() <= w {
        return wide;
    }
    let tight = format!("{} {} Mag {}", p.day, p.camera, p.number);
    if tight.chars().count() <= w {
        return tight;
    }
    let tail = format!(" {}", p.number);
    let room = w.saturating_sub(tail.chars().count());
    format!("{}{tail}", cut(&format!("{} {}", p.day, p.camera), room))
}

/// Has a list of `w` cells room for the day?
fn has_day(w: usize) -> bool {
    w >= DAY_W + PROJECT_LEAST + 1 + CAMERA_W + 1 + NUMBER_W
}

/// One row of a list, `w` cells: day, project, camera, number under [`heads`]. A narrow
/// list leaves the day out. A name of another shape takes the whole row.
pub fn columns(name: &str, w: usize) -> String {
    let Some(p) = parts(name) else { return format!("{:<w$}", cut_middle(name, w)) };
    row([&p.day, &p.project, p.camera, &p.number], w)
}

/// The heads of [`columns`].
pub fn heads(w: usize) -> String {
    row(["DAY", "PROJECT", "CAM", "MAG"], w)
}

fn row([day, project, camera, number]: [&str; 4], w: usize) -> String {
    let day = if has_day(w) { format!("{day:<DAY_W$}") } else { String::new() };
    // A longer camera takes its cells from the project: a cut camera says little.
    let camera_w = camera.chars().count().clamp(CAMERA_W, CAMERA_W + 3);
    let room = w.saturating_sub(day.chars().count() + camera_w + NUMBER_W + 2);
    format!("{day}{:<room$} {:<camera_w$} {number:>NUMBER_W$}", cut(project, room), cut(camera, camera_w))
}

/// A name of no mag, `…` in its middle, its last part (`_005`) kept whole.
fn cut_middle(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n <= w {
        return s.to_string();
    }
    let keep = w.saturating_sub(1);
    let last = s.rsplit('_').next().map_or(0, |p| p.chars().count());
    let tail = last.min(keep / 2);
    let front: String = s.chars().take(keep - tail).collect();
    let back: String = s.chars().skip(n - tail).collect();
    format!("{front}…{back}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: &str = "2025_05_20_Lions_At_Home_FX6_Mag03";

    #[test]
    fn a_person_reads_the_day_the_project_the_camera_and_the_number() {
        assert_eq!(on_screen(N), "20 May 2025 · Lions At Home · FX6 · Mag 03");
        assert_eq!(on_screen("2026_11_27_Night_FS5_MagNew"), "27 Nov 2026 · Night · FS5 · Mag new");
        for other in ["20261127_Olduvai-Gorge_A7III_video_a25b4c7b", "Wildlife_Lion_Wide_005", "x", ""] {
            assert_eq!(on_screen(other), other, "not a mag's name");
        }
    }

    #[test]
    fn a_long_name_gives_up_its_day_first_and_keeps_its_project_and_number() {
        assert_eq!(fitted(N, 42), on_screen(N));
        assert_eq!(fitted(N, 41), "Lions At Home · FX6 · Mag 03");
        assert_eq!(fitted(N, 20), "Lions At H… · Mag 03");
        assert_eq!(fitted(N, 4), "Mag…");
        for w in 0..50 {
            assert!(fitted(N, w).chars().count() <= w.max(1), "{w}");
        }
        assert_eq!(fitted("20261201_folder_without_a_day", 10), "202612…day", "not a mag's name");
    }

    #[test]
    fn inside_its_project_a_name_drops_the_project_and_keeps_its_number() {
        assert_eq!(in_project(N, 30), "20 May 2025 · FX6 · Mag 03");
        assert_eq!(in_project(N, 24), "20 May 2025 FX6 Mag 03");
        assert_eq!(in_project(N, 16), "20 May 2025 … 03");
        let long = "2026_11_27_FieldTests_A7III_Mag13";
        assert_eq!(in_project(long, 22), "27 Nov 2026 A7III 13");
    }

    #[test]
    fn in_a_list_the_parts_stand_under_their_heads() {
        let long = "2026_11_27_Big_Cat_Diary_And_More_sony-ilme-fx6_Mag113";
        for w in [22, 31, 32, 40, 60] {
            let widths: Vec<usize> = [heads(w), columns(N, w), columns(long, w), columns("20261201_x", w)]
                .iter()
                .map(|r| r.chars().count())
                .collect();
            assert_eq!(widths, [w; 4]);
        }
        assert_eq!(heads(37), "DAY         PROJECT        CAM    MAG");
        assert_eq!(columns(N, 37), "20 May 2025 Lions At Home  FX6     03");
        assert_eq!(columns(N, 24), "Lions At Home FX6     03", "no room for the day");
    }
}
