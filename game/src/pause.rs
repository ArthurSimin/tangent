//! The menu over a paused level. Like the original's, it is simply there: it
//! doesn't slide or fade in.

use crate::{
    assets::Assets,
    play::Progress,
    profile::Profile,
    render::{Canvas, HEIGHT, Look, PLAIN, View},
    settings::Window,
    ui::{Action, Button, Buttons, Slider, rgb},
};

pub struct Pause {
    pub buttons: Buttons,
    pub music: Slider,
    pub sound: Slider,
    /// Only the eye is left, to look at the level.
    hidden: bool,
    practice: bool,
    width: f32,
    /// How far the middle is above its usual height.
    up: f32,
}

/// What the menu says about the level.
pub struct Facts<'a> {
    pub name: &'a str,
    pub progress: Progress,
    /// How far this attempt got.
    pub percent: u32,
    /// Coins of this attempt and earlier ones.
    pub coins: [bool; 3],
}

impl Pause {
    pub fn new((width, height): View, practice: bool, profile: &Profile) -> Self {
        let mid = width / 2.0;
        let up = (height - HEIGHT) / 2.0;
        let mut this = Self {
            buttons: Buttons::default(),
            music: Slider::new(mid - 97.1, 70.3 + up, profile.music),
            sound: Slider::new(mid + 103.0, 70.3 + up, profile.sound),
            hidden: false,
            practice,
            width,
            up,
        };
        this.lay_out();
        this
    }

    fn lay_out(&mut self) {
        use Action::*;
        let (mid, right, up) = (self.width / 2.0, self.width - 36.0, self.up);
        let practice = if self.practice { "GJ_normalBtn_001" } else { "GJ_practiceBtn_001" };
        self.buttons = Buttons::default();
        self.buttons.list = if self.hidden {
            vec![Button::new("sideBtn_hide_001", self.width - 10.3, 304.8 + up * 2.0, 0.5, Peek)]
        } else {
            vec![
                Button::new(practice, mid - 123.3, 129.8 + up, 1.0, Practice),
                Button::new("GJ_playBtn2_001", mid - 38.7, 129.8 + up, 1.0, Resume),
                Button::new("GJ_menuBtn_001", mid + 46.8, 129.8 + up, 1.0, OpenLevels),
                Button::new("GJ_replayBtn_001", mid + 122.9, 129.8 + up, 1.0, Retry),
                Button::new("sideBtn_death_001", 36.0, 284.2 + up * 2.0, 1.0, Locked),
                Button::new("sideBtn_marker_001", 36.0, 250.0 + up * 2.0, 1.0, Locked),
                Button::new("sideBtn_quests_001", 36.0, 216.0 + up * 2.0, 1.0, Locked),
                Button::new("sideBtn_options_001", right, 284.2 + up * 2.0, 1.0, OpenPanel(Window::Options)),
                Button::new("sideBtn_hide_001", right, 250.0 + up * 2.0, 1.0, Peek),
            ]
        };
    }

    pub fn peek(&mut self) {
        self.hidden = !self.hidden;
        self.lay_out();
    }

    pub fn press(&mut self, assets: &Assets, x: f32, y: f32) {
        if self.hidden || !(self.music.press(x, y) || self.sound.press(x, y)) {
            self.buttons.press(assets, x, y);
        }
    }

    /// Returns whether a volume changed.
    pub fn drag(&mut self, assets: &Assets, x: f32, y: f32) -> bool {
        self.buttons.drag(assets, x, y);
        self.music.drag(x) | self.sound.drag(x)
    }

    pub fn release(&mut self) -> Action {
        self.music.release();
        self.sound.release();
        self.buttons.release()
    }

    pub fn draw(&self, canvas: &mut Canvas, facts: &Facts) {
        if self.hidden {
            canvas.fade = 0.4;
            self.buttons.draw(canvas);
            canvas.fade = 1.0;
            return;
        }
        let mid = self.width / 2.0;
        let dark = |opacity| Look::tinted([0.0; 3]).opacity(opacity);
        canvas.fill([0.0; 3], 75.0 / 255.0);
        let size = (self.width - 20.0, canvas.height - 20.0);
        canvas.panel("square04_001", mid, canvas.height / 2.0, size, 80.0 / 3.0, dark(150.0 / 255.0));

        let natural = canvas.assets.text_width("bigFont", facts.name);
        canvas.stick(2.0);
        canvas.text("bigFont", facts.name, mid, 287.3, (320.0 / natural).min(1.0), PLAIN);
        canvas.stick(1.0);
        let best = if self.practice { facts.progress.practice } else { facts.progress.best };
        canvas.text("goldFont", &format!("Best: {best}%"), mid, 253.0, 0.5, PLAIN);
        let (mode, color) = if self.practice {
            ("Practice Mode", rgb(0, 255, 255))
        } else {
            ("Normal Mode", rgb(0, 255, 0))
        };
        canvas.text("bigFont", mode, mid, 235.0, 0.5, PLAIN);
        canvas.sprite("GJ_progressBar_001", mid, 215.3, dark(125.0 / 255.0));
        if facts.percent > 0 {
            let part = facts.percent as f32 / 100.0;
            canvas.progress("GJ_progressBar_001", mid, 215.3, part, color);
        }
        canvas.text("bigFont", &format!("{}%", facts.percent), mid, 215.3, 0.5, PLAIN);

        if !self.practice {
            canvas.sprite("GJ_practiceTxt_001", mid - 190.0, 144.0, PLAIN);
            canvas.stick(0.0);
            for (i, &got) in facts.coins.iter().enumerate() {
                let coin = if got { "GJ_coinsIcon_001" } else { "GJ_coinsIcon_gray_001" };
                let opacity = if got { 1.0 } else { 0.5 };
                let x = mid + (i as f32 - 1.0) * 45.9;
                canvas.sprite(coin, x, 33.0, PLAIN.opacity(opacity));
            }
        }
        canvas.stick(1.0);
        canvas.sprite("GJ_musicIcon_001", mid - 190.5, 70.3, Look::scaled(0.6));
        canvas.sprite("GJ_sfxIcon_001", mid + 9.6, 70.3, PLAIN);
        canvas.stick(0.0);
        self.music.draw(canvas);
        self.sound.draw(canvas);
        self.buttons.draw(canvas);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_follow_the_pointer_only_while_held() {
        let mut menu = Pause::new((569.0, 320.0), false, &Profile::default());
        let assets = Assets::new(Default::default(), 2);
        assert!(!menu.drag(&assets, 100.0, 70.0));
        menu.press(&assets, menu.music.x, 70.0);
        assert!((menu.music.value - 0.5).abs() < 0.01);
        assert!(menu.drag(&assets, 0.0, 200.0) && menu.music.value == 0.0);
        menu.release();
        assert!(!menu.drag(&assets, 500.0, 70.0) && menu.sound.value == 1.0);
        menu.peek();
        menu.press(&assets, menu.sound.x, 70.0);
        assert_eq!(menu.sound.value, 1.0);
    }
}
