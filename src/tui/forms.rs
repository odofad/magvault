//! Parts of the forms both TUIs show: the requirement rows of a project (the Project
//! manager's create and edit, the client's temp project, the Job card).

use crate::cardinfo::{Gop, Requirements, Res, Summary, FPS_LIST};
use crate::tui::input::{step_or_none, step_some};

/// A value that ←→ change.
pub fn pick(shown: &str) -> String {
    format!("◀ {shown} ▶")
}

/// What a screen says of a project whose frame rate its first card with video will set
/// (Forgejo issue 81).
pub const RATE_NOT_SET: &str = "not set yet (photos only so far)";

/// The rate a project has from the card that is chosen.
pub fn from_card(fps: u32) -> String {
    format!("{fps} fps, from this card")
}

/// What a project asks of a card, in one line. `Unsorted` asks nothing.
pub fn asks(req: &Requirements, kind: crate::projects::Kind) -> String {
    if req.fps.is_some() || kind == crate::projects::Kind::Unassigned {
        return req.display();
    }
    let others = if req.is_empty() { String::new() } else { format!("{} · ", req.display()) };
    format!("{others}frame rate: {RATE_NOT_SET}")
}

/// Whether a form must have a frame rate, has it from the card, or may leave it to the first
/// card with video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    Needed,
    /// A fact: a project made in the field takes the rate of its first card.
    FromCard,
    MayWait,
}

impl Rate {
    /// For a new project made with this card chosen, and the rate it starts with. Only a card
    /// with several rates, or none that is listed, is asked about; the commonest comes first.
    pub fn from_card(card: Option<&Summary>) -> (Rate, Option<u32>) {
        let Some(card) = card.filter(|c| !c.only_photos()) else { return (Rate::MayWait, None) };
        match card.only_rate() {
            None => (Rate::Needed, card.rate()),
            rate => (Rate::FromCard, rate),
        }
    }

    /// For a project that exists: a rate that is set can be changed, not dropped.
    pub fn of(req: &Requirements) -> Rate {
        if req.fps.is_some() {
            Rate::Needed
        } else {
            Rate::MayWait
        }
    }
}

/// One requirement row: frame rate, resolution and GOP (each may stay unset).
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

    /// `◀ 25 fps ▶`; unset: `◀ required ▶` or `◀ not set yet ▶` for the frame rate,
    /// `◀ <unset> ▶` for the others (`none` in a project form, `any` on the Job card).
    pub fn value(self, req: &Requirements, rate: Rate, unset: &str) -> String {
        if let (ReqField::Fps, Rate::FromCard, Some(fps)) = (self, rate, req.fps) {
            return from_card(fps);
        }
        let no_rate = if rate == Rate::Needed { "required" } else { "not set yet" };
        let shown = match self {
            ReqField::Fps => req.fps.map_or_else(|| no_rate.to_string(), |f| format!("{f} fps")),
            ReqField::Res => req.res.map_or_else(|| unset.to_string(), |r| r.as_str().to_string()),
            ReqField::Gop => req.gop.map_or_else(|| unset.to_string(), |g| g.as_str().to_string()),
        };
        pick(&shown)
    }

    /// ← / →: the previous or next value (`by` -1 or +1).
    pub fn step(self, req: &mut Requirements, rate: Rate, by: i32) {
        match self {
            ReqField::Fps if rate == Rate::FromCard => {}
            ReqField::Fps if rate == Rate::MayWait => req.fps = step_or_none(&FPS_LIST, req.fps, by),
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
        let rate = Rate::Needed;
        assert_eq!(ReqField::Fps.value(&r, rate, "none"), "◀ required ▶");
        assert_eq!(ReqField::Fps.value(&r, Rate::MayWait, "none"), "◀ not set yet ▶");
        assert_eq!(ReqField::Res.value(&r, rate, "any"), "◀ any ▶");
        ReqField::Fps.step(&mut r, rate, 1);
        ReqField::Res.step(&mut r, rate, 1);
        assert_eq!((r.fps, ReqField::Fps.value(&r, rate, "none")), (Some(24), "◀ 24 fps ▶".to_string()));
        assert!(r.res.is_some());
        ReqField::Res.step(&mut r, rate, -1);
        assert_eq!(r.res, None, "back to unset");
        ReqField::Fps.step(&mut r, Rate::MayWait, -1);
        assert_eq!(r.fps, None, "and the rate, where the first card may set it");
    }

    #[test]
    fn a_new_project_takes_the_rate_of_its_card_and_asks_only_when_there_are_several() {
        let card = |rates: &[&str]| {
            let clips: Vec<_> = rates.iter().map(|r| (Some(r.to_string()), None, None)).collect();
            Rate::from_card(Some(&crate::cardinfo::summarize_stored(&clips)))
        };
        assert_eq!(Rate::from_card(None), (Rate::MayWait, None), "no card yet: the first one sets it");
        assert_eq!(card(&["25", "25"]), (Rate::FromCard, Some(25)));
        assert_eq!(card(&["24", "24000/1001"]), (Rate::FromCard, Some(24)), "both are 24");
        assert_eq!(card(&["25", "50", "50"]), (Rate::Needed, Some(50)), "the commonest first");
        assert_eq!(card(&["120"]), (Rate::Needed, None), "not a rate a project can have");
        let mut r = Requirements::parse("fps=25");
        ReqField::Fps.step(&mut r, Rate::FromCard, 1);
        assert_eq!(ReqField::Fps.value(&r, Rate::FromCard, "none"), "25 fps, from this card", "a fact, not a choice");
    }

    #[test]
    fn a_project_without_a_frame_rate_says_that_the_first_card_sets_it() {
        use crate::projects::Kind;
        let asks = |r: &str, kind| asks(&Requirements::parse(r), kind);
        assert_eq!(asks("fps=25 res=HD", Kind::Real), "25 fps · HD");
        assert_eq!(asks("", Kind::Temp), "frame rate: not set yet (photos only so far)");
        assert_eq!(asks("res=HD", Kind::Real), "HD · frame rate: not set yet (photos only so far)");
        assert_eq!(asks("", Kind::Unassigned), "none");
    }
}
