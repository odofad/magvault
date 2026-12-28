//! Parts of the forms both TUIs show: the requirement rows of a project (the Project
//! manager's create and edit, the client's temp project, the Job card).

use crate::cardinfo::{Gop, Requirements, Res, FPS_LIST};
use crate::tui::input::{step_or_none, step_some};

/// A value that ←→ change.
pub fn pick(shown: &str) -> String {
    format!("◀ {shown} ▶")
}

/// One requirement row: frame rate (required), resolution and GOP (each may stay unset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReqField {
    Fps,
    Res,
    Gop,
}

impl ReqField {
    pub const ALL: [ReqField; 3] = [ReqField::Fps, ReqField::Res, ReqField::Gop];

    pub fn label(self) -> &'static str {
        match self {
            ReqField::Fps => "Frame rate",
            ReqField::Res => "Resolution",
            ReqField::Gop => "GOP",
        }
    }

    /// `◀ 25 fps ▶`; unset: `◀ required ▶` for the frame rate, `◀ <unset> ▶` for the others
    /// (`none` in a project form, `any` on the Job card).
    pub fn value(self, req: &Requirements, unset: &str) -> String {
        let shown = match self {
            ReqField::Fps => req.fps.map_or_else(|| "required".to_string(), |f| format!("{f} fps")),
            ReqField::Res => req.res.map_or_else(|| unset.to_string(), |r| r.as_str().to_string()),
            ReqField::Gop => req.gop.map_or_else(|| unset.to_string(), |g| g.as_str().to_string()),
        };
        pick(&shown)
    }

    /// ← / →: the previous or next value (`by` -1 or +1).
    pub fn step(self, req: &mut Requirements, by: i32) {
        match self {
            ReqField::Fps => req.fps = step_some(&FPS_LIST, req.fps, by),
            ReqField::Res => req.res = step_or_none(&Res::ALL, req.res, by),
            ReqField::Gop => req.gop = step_or_none(&Gop::ALL, req.gop, by),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_requirement_row_shows_and_steps_its_value() {
        let mut r = Requirements::default();
        assert_eq!(ReqField::Fps.value(&r, "none"), "◀ required ▶");
        assert_eq!(ReqField::Res.value(&r, "any"), "◀ any ▶");
        ReqField::Fps.step(&mut r, 1);
        ReqField::Res.step(&mut r, 1);
        assert_eq!((r.fps, ReqField::Fps.value(&r, "none")), (Some(24), "◀ 24 fps ▶".to_string()));
        assert!(r.res.is_some());
        ReqField::Res.step(&mut r, -1);
        assert_eq!(r.res, None, "back to unset");
    }
}
