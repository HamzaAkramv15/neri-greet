// Состояние экрана входа и его отрисовка. Лицо — общее с экраном блокировки шелла
// (neri_px::face): обои под вуалью, часы, дата, 闇. Под ним — пользователь, поле пароля, строка
// состояния; внизу слева — сеанс и раскладка, по центру — сон, перезагрузка, выключение,
// вверху слева — имя машины (что из этого видно — настройки, data::Opts). Появление — проявлением
// клетками из чёрного, уход — в чёрный; последний кадр ухода целиком чёрный: его и видно, пока
// greetd запускает сеанс.

use crate::data::{Opts, Session, User};
use neri_px::font::{self, PX};
use neri_px::gfx::{BoxStyle, Img, C, R};
use neri_px::look::Look;
use neri_px::ui::{Action, Cur, Field, Tone};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Block,
    Field,
    Submit,
    Peek,
    UserPrev,
    UserNext,
    Session,
    Layout,
    Sleep,
    Reboot,
    PowerOff,
}

impl Action for Act {
    fn block() -> Self {
        Act::Block
    }
}

pub type Ui<'a, 'b> = neri_px::ui::Ui<'a, 'b, Act>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// пароль выбранного пользователя
    Pass,
    /// имя (пользователей не нашлось — вводят сами)
    Name,
    /// ждём greetd
    Busy,
    /// отвечаем на вопрос PAM (второй фактор, смена пароля)
    Prompt { hidden: bool },
    /// сеанс запущен, экран уходит
    Done,
}

pub struct G {
    pub look: Look,
    pub opts: Opts,
    /// обои с впечённой вуалью (face::bake)
    pub wall: Option<Img>,
    pub veil: C,
    pub users: Vec<User>,
    /// выбранный; users.len() — «другой пользователь» (имя вводят)
    pub user: usize,
    /// имя, введённое руками (Phase::Name)
    pub typed: String,
    pub sessions: Vec<Session>,
    pub session: usize,
    /// коды раскладок из вида шелла (us, ru) или имена niri
    pub layouts: Vec<String>,
    pub layout: usize,
    pub caps: bool,
    pub shift: bool,
    pub num: bool,
    /// the eye in the field: the password is shown for a moment
    pub peek: bool,
    pub field: Field,
    pub phase: Phase,
    /// вопрос PAM над полем
    pub prompt: String,
    pub status: String,
    /// строка состояния — ошибка (сообщение PAM об ошибке)
    pub bad: bool,
    pub fails: u32,
    pub shake: Option<Instant>,
    pub host: String,
    /// выключить и перезагрузить можно (logind или elogind)
    pub power: bool,
    pub blink: bool,
    /// появление; уход — с момента входа
    pub born: Instant,
    pub gone: Option<Instant>,
    pub demo: bool,
}

const IN_MS: f32 = 420.0;
const OUT_MS: f32 = 260.0;

impl G {
    pub fn user_name(&self) -> String {
        if self.name_mode() {
            return self.typed.clone();
        }
        self.users.get(self.user).map(|u| u.name.clone()).unwrap_or_else(|| self.typed.clone())
    }

    /// имя вводят руками: так настроено, списка нет или выбран «другой пользователь»
    pub fn name_mode(&self) -> bool {
        !self.opts.list || self.user >= self.users.len()
    }

    /// с чего начинать ввод (после ошибки, отмены, смены пользователя)
    pub fn first_phase(&self) -> Phase {
        if self.name_mode() {
            Phase::Name
        } else {
            Phase::Pass
        }
    }

    /// стрелки выбора: список включён и в нём кто-то есть (последняя позиция — «другой»)
    pub fn can_pick(&self) -> bool {
        self.opts.list && !self.users.is_empty()
    }

    /// новая картинка обоев: вуаль впекается сразу, кадр потом — копирование
    pub fn set_wall(&mut self, wall: Option<Img>) {
        self.wall = wall.map(|mut i| {
            neri_px::face::bake(&mut i, self.veil);
            i
        });
    }

    /// проявление: 0..1 при появлении, 1..0 при уходе
    pub fn reveal(&self) -> f32 {
        let d = |ms: f32| self.look.dur(ms);
        if let Some(g) = self.gone {
            let k = d(OUT_MS);
            return if k <= 0.0 { 0.0 } else { 1.0 - (g.elapsed().as_millis() as f32 / k).min(1.0).powi(2) };
        }
        let k = d(IN_MS);
        if k <= 0.0 {
            return 1.0;
        }
        let x = (self.born.elapsed().as_millis() as f32 / k).min(1.0);
        1.0 - (1.0 - x).powi(3)
    }

    /// уход доигран: можно выходить
    pub fn out_done(&self) -> bool {
        self.gone.is_some_and(|g| g.elapsed().as_millis() as f32 >= self.look.dur(OUT_MS))
    }
}

/// подпись кнопки раскладки: код («US»)
fn layout_label(g: &G) -> String {
    g.layouts.get(g.layout).map(|s| s.to_uppercase()).unwrap_or_default()
}

pub fn draw(ui: &mut Ui, g: &G, w: i32, h: i32, main: bool) {
    let t = ui.t;
    let k = g.reveal();
    if g.gone.is_some() && k <= 0.0 {
        // ушли: целиком чёрный кадр (его держит экран, пока запускается сеанс)
        ui.cv.clear(C(0xff000000));
        ui.anim = true;
        return;
    }
    neri_px::face::backdrop_with(ui, g.wall.as_ref(), w, h, g.veil, g.wall.is_some());
    let dy = if g.opts.clock { neri_px::face::clock(ui, w, h) - 30 } else { h / 2 - 90 };
    if g.opts.kanji {
        neri_px::face::kanji(ui, w, h);
    }
    ui.zone(R::new(0, 0, w, h), Act::Block, Cur::Default);
    if main {
        if neri_px::style::is_orbit() {
            draw_login_orbit(ui, g, w, dy);
        } else {
            draw_login(ui, g, w, dy);
        }
        // имя машины, внизу — сеанс, раскладка, питание
        if g.opts.host {
            ui.text(PX, 24, 20, &g.host.clone(), t.text_faint);
        }
        let by = h - 56;
        let mut x = 24;
        if !g.sessions.is_empty() {
            let name = g.sessions.get(g.session).map(|s| s.name.clone()).unwrap_or_default();
            let bw = ui.w(PX, &name) + 44;
            // сеанс уходит greetd с паролем: пока идёт вход (и второй вопрос PAM), его уже не сменить
            ui.button(R::new(x, by, bw, 32), &name, "grid", Tone::Plain, false, matches!(g.phase, Phase::Pass | Phase::Name), Act::Session);
            x += bw + 8;
        }
        if g.layouts.len() > 1 {
            let l = layout_label(g);
            let bw = ui.w(PX, &l) + 44;
            ui.button(R::new(x, by, bw, 32), &l, "keys", Tone::Plain, false, true, Act::Layout);
        }
        if g.opts.power && g.power {
            let btns: [(&str, &str, Act); 3] = [("сон", "moon", Act::Sleep), ("перезагрузка", "reboot", Act::Reboot), ("выключить", "power", Act::PowerOff)];
            let ws: Vec<i32> = btns.iter().map(|b| ui.w(PX, b.0) + 44).collect();
            let total: i32 = ws.iter().sum::<i32>() + 8 * (ws.len() as i32 - 1);
            let mut x = (w - total) / 2;
            for (b, bw) in btns.into_iter().zip(ws) {
                ui.button(R::new(x, by, bw, 32), b.0, b.1, Tone::Ghost, false, true, b.2);
                x += bw + 8;
            }
        }
    }
    if k < 1.0 {
        ui.cv.dissolve(k, 2);
        ui.anim = true;
    }
}

fn draw_login(ui: &mut Ui, g: &G, w: i32, dy: i32) {
    let t = ui.t;
    let fw = 380;
    let mut fx = (w - fw) / 2;
    if let Some(s) = g.shake {
        let e = s.elapsed().as_millis() as i32;
        if e < 420 {
            fx += [8, -8, 6, -6, 4, -4, 0][(e / 60) as usize % 7];
            ui.anim = true;
        }
    }
    let fy = dy + 70;
    // кто входит: имя (и настоящее имя бледнее), стрелки — другой пользователь
    let name_phase = g.phase == Phase::Name;
    let asking_name = name_phase || (g.name_mode() && g.typed.is_empty());
    ui.cv.icon(if asking_name { "user" } else { "lock" }, fx, fy - 26, 2, t.red);
    if !asking_name {
        let u = if g.name_mode() { None } else { g.users.get(g.user) };
        let login = u.map(|u| u.name.clone()).unwrap_or_else(|| g.typed.clone());
        let nw = ui.cv.text_in(ui.f, PX, R::new(fx + 22, fy - 30, fw - 90, 20), &login, t.text);
        if let Some(real) = u.map(|u| u.real.clone()).filter(|r| !r.is_empty() && *r != login) {
            ui.cv.text_in(ui.f, PX, R::new(fx + 30 + nw, fy - 30, fw - 120 - nw, 20), &real, t.text_faint);
        }
    } else {
        let q = if g.can_pick() { "другой пользователь" } else { "кто входит?" };
        ui.text_in(PX, R::new(fx + 22, fy - 30, fw - 90, 20), q, t.text);
    }
    if g.can_pick() && matches!(g.phase, Phase::Pass | Phase::Name) {
        ui.ghost(R::new(fx + fw - 54, fy - 34, 26, 24), "left", Act::UserPrev);
        ui.ghost(R::new(fx + fw - 26, fy - 34, 26, 24), "right", Act::UserNext);
    }
    let fr = R::new(fx, fy, fw, 36);
    ui.cv.pxbox(R::new(fr.x - 6, fr.y - 6, fr.w + 12, fr.h + 12), &BoxStyle::new(t.glass_panel(), t.border).shadow(4));
    // скрыт ли ввод — из фазы, подсказка — отдельно (CodeQL принимал литерал рядом с ней за пароль)
    let masked = !matches!(g.phase, Phase::Name | Phase::Prompt { hidden: false });
    let hint = match g.phase {
        Phase::Name => "имя пользователя".to_string(),
        Phase::Prompt { .. } => g.prompt.trim().trim_end_matches(':').to_lowercase(),
        _ => "пароль".to_string(),
    };
    let focused = g.phase != Phase::Busy && g.phase != Phase::Done;
    ui.field(fr, &g.field, &hint, focused, masked, Act::Field);
    // caps lock — значок в поле, всегда, пока включён: при неверном пароле он нужнее всего
    if g.caps {
        let label = "CAPS";
        let bw = ui.w(font::PX, label) + 12;
        let b = R::new(fr.right() - bw - 6, fr.y + (fr.h - 18) / 2, bw, 18);
        ui.cv.fill(b, t.warn.alpha(0.22));
        ui.cv.fill(R::new(b.x, b.y, b.w, 1), t.warn);
        ui.cv.fill(R::new(b.x, b.bottom() - 1, b.w, 1), t.warn);
        ui.text_center(font::PX, b, label, t.warn);
    }
    // состояние: проверка, ошибка, caps lock, подсказка
    let (status, sc) = if !g.status.is_empty() {
        (g.status.clone(), if g.bad || g.fails > 0 { t.ember } else { t.text_dim })
    } else if g.phase == Phase::Busy {
        ("проверяю…".to_string(), t.text_dim)
    } else if g.fails > 0 {
        (crate::tf!("неверно ×{}", "wrong ×{}", "incorreta ×{}", g.fails), t.ember)
    } else if g.demo {
        ("демо: пароль neri, esc — выйти".to_string(), t.text_faint)
    } else {
        ("enter — войти".to_string(), t.text_faint)
    };
    ui.text_center(font::PX, R::new(fx - 60, fy + 48, fw + 120, 20), &status, sc);
}

/// the Orbit login: the same places as before (who is signing in above the field, the field, the hint below it), drawn as glass: an avatar
/// disc, a round field with a lock inside, a round arrow that sends it, the key states as small chips in the field
fn draw_login_orbit(ui: &mut Ui, g: &G, w: i32, dy: i32) {
    use neri_px::orbit;
    let t = ui.t;
    let fw = 420;
    let mut fx = (w - fw) / 2;
    if let Some(s) = g.shake {
        let e = s.elapsed().as_millis() as i32;
        if e < 420 {
            fx += [10, -10, 7, -7, 4, -4, 0][(e / 60) as usize % 7];
            ui.anim = true;
        }
    }
    let fy = dy + 100;
    let accent = t.red;
    // who is signing in: avatar disc, the name (the real name fainter), the arrows to another user on the right
    let name_phase = g.phase == Phase::Name;
    let asking_name = name_phase || (g.name_mode() && g.typed.is_empty());
    let row = R::new(fx, fy - 50, fw, 36);
    let av = R::new(row.x + 2, row.y + 2, 32, 32);
    orbit::pill(ui, av, accent.alpha(0.20), accent.alpha(0.55));
    let (login, real) = if asking_name {
        (String::new(), String::new())
    } else {
        let u = if g.name_mode() { None } else { g.users.get(g.user) };
        let login = u.map(|u| u.name.clone()).unwrap_or_else(|| g.typed.clone());
        let real = u.map(|u| u.real.clone()).filter(|r| !r.is_empty() && *r != login).unwrap_or_default();
        (login, real)
    };
    match login.chars().next().filter(|_| !asking_name) {
        Some(c) => {
            ui.text_center(font::px(15), av, &c.to_uppercase().to_string(), accent);
        }
        None => orbit::glyph(ui, "user", av, 18, accent),
    }
    let tx = av.right() + 10;
    if asking_name {
        let q = if g.can_pick() { "другой пользователь" } else { "кто входит?" };
        ui.text_in(font::px(15), R::new(tx, row.y, fw - 110, row.h), q, t.text_hi);
    } else {
        let nw = ui.cv.text_in(ui.f, font::px(15), R::new(tx, row.y, fw - 110, row.h), &login, t.text_hi);
        if !real.is_empty() {
            ui.cv.text_in(ui.f, PX, R::new(tx + nw + 8, row.y, (fw - 118 - nw).max(0), row.h), &real, t.text_faint);
        }
    }
    if g.can_pick() && matches!(g.phase, Phase::Pass | Phase::Name) {
        orbit::icon_btn(ui, R::new(row.right() - 68, row.y + 2, 32, 32), "left", false, true, Act::UserPrev);
        orbit::icon_btn(ui, R::new(row.right() - 32, row.y + 2, 32, 32), "right", false, true, Act::UserNext);
    }
    // the field: a round glass bar, the accent ring when it has the keys, a soft halo
    let fr = R::new(fx, fy, fw, 50);
    let focused = g.phase != Phase::Busy && g.phase != Phase::Done;
    let bad = g.fails > 0 || g.bad;
    let ring = if bad { t.ember } else { accent };
    if focused {
        ui.cv.rounded(R::new(fr.x - 4, fr.y - 4, fr.w + 8, fr.h + 8), fr.h / 2 + 4, ring.alpha(0.18));
    }
    orbit::pill(ui, fr, t.code_bg.alpha(0.82), if focused { ring } else { t.border });
    orbit::glyph(ui, if asking_name { "user" } else { "lock" }, R::new(fr.x + 12, fr.y + 9, 32, 32), 20, if focused { ring } else { t.text_dim });
    let masked = !matches!(g.phase, Phase::Name | Phase::Prompt { hidden: false });
    let hint = match g.phase {
        Phase::Name => "имя пользователя".to_string(),
        Phase::Prompt { .. } => g.prompt.trim().trim_end_matches(':').to_lowercase(),
        _ => "пароль".to_string(),
    };
    // keys on the right: the arrow that sends, and (before it) the key states
    let send = R::new(fr.right() - 44, fr.y + 7, 36, 36);
    let mut right = send.x - 8;
    let chip = |ui: &mut Ui, right: &mut i32, label: &str, c: C| {
        let bw = ui.w(font::px(11), label) + 14;
        let b = R::new(*right - bw, fr.y + (fr.h - 20) / 2, bw, 20);
        orbit::pill(ui, b, c.alpha(0.20), c.alpha(0.7));
        ui.text_center(font::px(11), b, label, c);
        *right -= bw + 6;
    };
    if g.caps {
        chip(ui, &mut right, "CAPS", t.warn);
    }
    if g.shift {
        chip(ui, &mut right, "SHIFT", t.text);
    }
    if g.num {
        chip(ui, &mut right, "123", t.text_dim);
    }
    // the eye: hold to see what is typed (a mistake in a long password is found by looking, not by trying)
    if masked && !g.field.text.is_empty() {
        let eye = R::new(right - 28, fr.y + (fr.h - 28) / 2, 28, 28);
        if ui.hover(eye) || g.peek {
            orbit::pill(ui, eye, t.text_faint.alpha(0.16), t.border);
        }
        orbit::glyph(ui, "eye", eye, 16, if g.peek { accent } else { t.text_dim });
        ui.zone(eye, Act::Peek, Cur::Pointer);
        right -= 34;
    }
    let inner = R::new(fr.x + 50, fr.y, (right - fr.x - 56).max(40), fr.h);
    if masked && !g.field.text.is_empty() && !g.peek {
        // round dots, not squares; the cursor after the last one
        let n = g.field.text.chars().count() as i32;
        let step = 15;
        let visible = (inner.w / step).max(1);
        let from = (n - visible).max(0);
        ui.cv.push_clip(inner);
        for i in from..n {
            let x = inner.x + (i - from) * step;
            ui.cv.rounded(R::new(x + 2, fr.y + fr.h / 2 - 4, 9, 9), 4, t.text_hi);
        }
        if focused && ui.blink {
            ui.cv.fill(R::new(inner.x + (n - from) * step + 2, fr.y + fr.h / 2 - 9, 2, 18), ring);
        }
        ui.cv.pop_clip();
    } else {
        ui.field_text(inner, &g.field, &hint, focused, masked && !g.peek, Some((t.text_faint, ring)));
    }
    ui.zone(R::new(fr.x, fr.y, send.x - fr.x, fr.h), Act::Field, Cur::Text);
    // the arrow that sends it (the accent when there is something to send)
    let ready = focused && !g.field.text.is_empty();
    orbit::pill(ui, send, if ready { accent } else { t.text_faint.alpha(0.18) }, if ready { accent } else { t.border });
    orbit::glyph(ui, "right", send, 16, if ready { t.bg } else { t.text_faint });
    if ready {
        ui.zone(send, Act::Submit, Cur::Pointer);
    }
    // the state: checking, wrong, caps lock, the hint
    let (status, sc) = if !g.status.is_empty() {
        (g.status.clone(), if bad { t.ember } else { t.text_dim })
    } else if g.phase == Phase::Busy {
        ("проверяю…".to_string(), t.text_dim)
    } else if g.fails > 0 {
        (crate::tf!("неверно ×{}", "wrong ×{}", "incorreta ×{}", g.fails), t.ember)
    } else if g.demo {
        ("демо: пароль neri, esc — выйти".to_string(), t.text_faint)
    } else if g.caps {
        ("Caps Lock включён".to_string(), t.warn)
    } else {
        ("enter — войти".to_string(), t.text_faint)
    };
    ui.text_center(font::PX, R::new(fx - 60, fr.bottom() + 12, fw + 120, 22), &status, sc);
}
