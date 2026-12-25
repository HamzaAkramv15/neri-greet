// The hand-over from the login screen to the desktop: black to black, no other colour in between.
//
//   Idle -> Fade (the scene goes to solid black over FADE_MS; none when motion is off)
//        -> Black (a solid black frame is on every screen; we wait for it to be shown)
//        -> Hold (shown; one more black frame, and at least HOLD_MS of black in all)
//        -> Exit (niri of the login screen quits; the shell then fades in from black)
//
// greetd starts the session only after the greeter has left, so the greeter cannot watch it start:
// «the password was right» (greetd took the session) is what begins the fade, and the exit is held
// until the black frame has really been presented, for HOLD_MS. If no frame is ever presented (a
// screen that is off), the exit still comes after FAILSAFE_MS of black. Time is passed in (ms), so
// the whole machine is tested without a screen.

/// the fade to black: the shell's SLOW motion token, the same as its fade in from black
pub const FADE_MS: f32 = 350.0;
/// at least this long of solid black before the exit, when the exit itself cannot be held
pub const HOLD_MS: u64 = 350;
/// no frame was presented in this time after the black one was drawn: leave anyway
pub const FAILSAFE_MS: u64 = 900;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Wait,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    Idle,
    Fade,
    Black,
    Hold,
    Done,
}

#[derive(Debug, Default)]
pub struct Handover {
    /// fade length in ms after the motion settings (0: no fade, black at once)
    fade: f32,
    started: Option<u64>,
    black_at: Option<u64>,
    shown_at: Option<u64>,
    done: bool,
}

impl Handover {
    pub fn begin(&mut self, now: u64, fade_ms: f32) {
        if self.started.is_none() {
            self.started = Some(now);
            self.fade = fade_ms.max(0.0);
        }
    }

    pub fn active(&self) -> bool {
        self.started.is_some()
    }

    /// brightness of the scene: 1 untouched, 0 solid black
    pub fn level(&self, now: u64) -> f32 {
        let Some(s) = self.started else { return 1.0 };
        if self.fade <= 0.0 {
            return 0.0;
        }
        let t = ((now.saturating_sub(s)) as f32 / self.fade).min(1.0);
        let e = t * t * (3.0 - 2.0 * t);
        1.0 - e
    }

    pub fn stage(&self) -> Stage {
        if self.done {
            Stage::Done
        } else if self.started.is_none() {
            Stage::Idle
        } else if self.shown_at.is_some() {
            Stage::Hold
        } else if self.black_at.is_some() {
            Stage::Black
        } else {
            Stage::Fade
        }
    }

    /// `presented`: how many black frames every screen has had shown (frame callbacks of black frames);
    /// `screens`: false when there is no screen to wait for
    pub fn tick(&mut self, now: u64, presented: u32, screens: bool) -> Step {
        if self.started.is_none() {
            return Step::Wait;
        }
        if self.done {
            return Step::Exit;
        }
        if self.level(now) > 0.0 {
            return Step::Wait;
        }
        let black = *self.black_at.get_or_insert(now);
        if presented >= 1 && self.shown_at.is_none() {
            self.shown_at = Some(now);
        }
        let held = self.shown_at.is_some_and(|s| presented >= 2 && now.saturating_sub(s) >= HOLD_MS);
        // no screen, or none ever answers: still at least HOLD_MS of black (nothing to show), then go
        let stuck = now.saturating_sub(black) >= FAILSAFE_MS || (!screens && now.saturating_sub(black) >= HOLD_MS);
        if held || stuck {
            self.done = true;
            return Step::Exit;
        }
        Step::Wait
    }
}

/// scale the colour of every pixel of an opaque frame (0xAARRGGBB) by `level`: a true fade, no pattern
pub fn darken(buf: &mut [u32], level: f32) {
    if level >= 1.0 {
        return;
    }
    let m = (level.clamp(0.0, 1.0) * 256.0) as u32;
    for p in buf.iter_mut() {
        let (r, g, b) = ((*p >> 16) & 0xff, (*p >> 8) & 0xff, *p & 0xff);
        *p = 0xff00_0000 | (((r * m) >> 8) << 16) | (((g * m) >> 8) << 8) | ((b * m) >> 8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(fade: f32, frames: &[(u64, u32)]) -> Vec<(u64, Stage, Step)> {
        let mut h = Handover::default();
        h.begin(0, fade);
        frames.iter().map(|&(t, p)| (t, h.stage(), h.tick(t, p, true))).collect()
    }

    #[test]
    fn idle_does_nothing() {
        let mut h = Handover::default();
        assert_eq!(h.level(100), 1.0);
        assert_eq!(h.tick(10_000, 5, true), Step::Wait);
        assert_eq!(h.stage(), Stage::Idle);
    }

    #[test]
    fn fade_goes_from_scene_to_black_and_never_back() {
        let mut h = Handover::default();
        h.begin(1000, FADE_MS);
        assert_eq!(h.level(1000), 1.0);
        let mut last = 1.0;
        for t in (1000..1400).step_by(16) {
            let l = h.level(t);
            assert!(l <= last + 1e-6, "brightness went up at {t}");
            last = l;
        }
        assert!(h.level(1175) > 0.4 && h.level(1175) < 0.6, "midpoint {}", h.level(1175));
        assert_eq!(h.level(1350), 0.0);
        assert_eq!(h.level(9999), 0.0);
        // still fading: no exit however many frames were shown
        assert_eq!(h.tick(1200, 9, true), Step::Wait);
        assert_eq!(h.stage(), Stage::Fade);
    }

    #[test]
    fn waits_for_the_black_frame_to_be_shown_then_holds_one_more_frame() {
        let r = run(FADE_MS, &[(100, 0), (350, 0), (366, 0), (380, 1), (400, 1), (740, 1), (750, 2)]);
        assert_eq!(r[3].1, Stage::Black); // stage seen before the tick that notes the shown frame
        // not before the black frame was shown, not before a second one, not before HOLD_MS
        assert!(r[..6].iter().all(|x| x.2 == Step::Wait), "{r:?}");
        assert_eq!(r[6].2, Step::Exit, "{r:?}");
    }

    #[test]
    fn needs_hold_time_even_when_frames_come_fast() {
        let r = run(FADE_MS, &[(350, 0), (360, 1), (370, 2), (600, 3), (709, 4), (710, 4)]);
        assert!(r[..5].iter().all(|x| x.2 == Step::Wait), "{r:?}");
        assert_eq!(r[5].2, Step::Exit);
    }

    #[test]
    fn motion_off_is_black_at_once_but_still_held() {
        let mut h = Handover::default();
        h.begin(0, 0.0);
        assert_eq!(h.level(0), 0.0);
        assert_eq!(h.tick(0, 0, true), Step::Wait);
        assert_eq!(h.tick(10, 1, true), Step::Wait);
        assert_eq!(h.tick(20, 2, true), Step::Wait);
        assert_eq!(h.tick(10 + HOLD_MS, 2, true), Step::Exit);
    }

    #[test]
    fn no_frame_ever_shown_leaves_after_the_failsafe_not_before() {
        let mut h = Handover::default();
        h.begin(0, FADE_MS);
        assert_eq!(h.tick(350, 0, true), Step::Wait);
        assert_eq!(h.tick(350 + FAILSAFE_MS - 1, 0, true), Step::Wait);
        assert_eq!(h.tick(350 + FAILSAFE_MS, 0, true), Step::Exit);
    }

    #[test]
    fn no_screens_still_shows_black_for_the_hold() {
        let mut h = Handover::default();
        h.begin(0, FADE_MS);
        assert_eq!(h.tick(350, 0, false), Step::Wait);
        assert_eq!(h.tick(350 + HOLD_MS - 1, 0, false), Step::Wait);
        assert_eq!(h.tick(350 + HOLD_MS, 0, false), Step::Exit);
    }

    #[test]
    fn exit_is_final_and_begin_twice_does_not_restart() {
        let mut h = Handover::default();
        h.begin(0, FADE_MS);
        h.begin(5000, FADE_MS);
        assert_eq!(h.level(350), 0.0);
        h.tick(350, 0, true);
        assert_eq!(h.tick(350 + FAILSAFE_MS, 0, true), Step::Exit);
        assert_eq!(h.tick(99_999, 0, true), Step::Exit);
        assert_eq!(h.stage(), Stage::Done);
    }

    #[test]
    fn darken_is_a_true_fade_to_solid_black() {
        let mut b = vec![0xff80_40c0u32, 0xffff_ffff];
        darken(&mut b, 0.5);
        assert_eq!(b[0], 0xff40_2060);
        assert_eq!(b[1], 0xff7f_7f7f);
        darken(&mut b, 0.0);
        assert_eq!(b, vec![0xff00_0000, 0xff00_0000]);
        let mut c = vec![0xff12_3456u32];
        darken(&mut c, 1.0);
        assert_eq!(c[0], 0xff12_3456);
    }
}
