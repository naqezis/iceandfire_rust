//! The bestiary's screen (`GuiBestiary`, `IndexPageButton`, `ChangePageButton`): the book open on
//! its register of kinds, ten to a spread, or on a kind's spreads: the pictures, items and
//! recipes its text file names, the kind's own drawings, the text in two columns and the title.
//!
//! The drawing keeps the original's pose: a [`Painter`] carries the scale and the offset the
//! original pushes and pops, so the coordinates are the original's.
use super::{pages, KINDS, PAGE_SOUND};
use mod_api::{
    ClientHost, DrawContext, Flow, Identifier, ItemKey, PackType, ScreenClosingEvent,
    ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent, SoundPlay,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

const MOD: &str = crate::MOD_ID;
/// The book (`X`, `Y`).
const W: i32 = 390;
const H: i32 = 245;
const BOOK: &str = "iceandfire:gui/bestiary/bestiary";
const WIDGETS: &str = "iceandfire:gui/bestiary/widgets";
pub(super) const D0: &str = "iceandfire:gui/bestiary/drawings_0";
pub(super) const D1: &str = "iceandfire:gui/bestiary/drawings_1";
/// The text's colour, the title's, and the register's labels (`0X303030`, `0X7A756A`, white).
const INK: u32 = 0xFF30_3030;
const TITLE: u32 = 0xFF7A_756A;

/// The book as it is open.
struct Book {
    /// The kinds it holds, in the enum's order (`allPageTypes`).
    kinds: Vec<usize>,
    index: bool,
    index_page: i32,
    index_total: i32,
    kind: Option<usize>,
    page: i32,
}

static OPEN: LazyLock<Mutex<Option<Book>>> = LazyLock::new(|| Mutex::new(None));
/// The text files read so far, by resource.
static TEXTS: LazyLock<Mutex<HashMap<String, Option<Arc<[String]>>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static KEYS: LazyLock<Mutex<HashMap<String, Option<ItemKey>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The client's ticks (`player.tickCount`'s stand-in for the switching pictures).
static TICKS: AtomicI32 = AtomicI32::new(0);
/// The GUI's size at the last frame, for the clicks.
static SIZE: Mutex<[f32; 2]> = Mutex::new([0.0, 0.0]);

/// `openBestiaryGui`: the book with `kinds`, on its register.
pub fn open(host: &mut dyn ClientHost, kinds: Vec<usize>) {
    let total = if kinds.is_empty() { 1 } else { (kinds.len() as i32 + 9) / 10 };
    *OPEN.lock().unwrap_or_else(|p| p.into_inner()) = Some(Book { kinds, index: true, index_page: 0, index_total: total, kind: None, page: 0 });
    let _ = host.mod_screen_open(MOD);
}

fn ours(host: &dyn ClientHost) -> bool {
    host.mod_screen() == Some(MOD)
}

pub fn client_tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

pub fn closing(host: &dyn ClientHost, _event: &mut ScreenClosingEvent<'_>) {
    if ours(host) {
        OPEN.lock().unwrap_or_else(|p| p.into_inner()).take();
    }
}

fn item_key(host: &dyn ClientHost, id: &str) -> Option<ItemKey> {
    let mut keys = KEYS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(k) = keys.get(id) {
        return *k;
    }
    let key = Identifier::parse(id).ok().and_then(|i| host.item_key(&i));
    keys.insert(id.to_string(), key);
    key
}

/// The original's pose: GUI = (x · sx + tx, y · sy + ty).
pub(super) struct Painter<'a> {
    host: &'a dyn ClientHost,
    draw: &'a mut dyn DrawContext,
    pose: [f32; 4],
    stack: Vec<[f32; 4]>,
}

impl<'a> Painter<'a> {
    fn new(host: &'a dyn ClientHost, draw: &'a mut dyn DrawContext, pose: [f32; 4]) -> Self {
        Painter { host, draw, pose, stack: Vec::new() }
    }

    pub(super) fn push(&mut self) {
        self.stack.push(self.pose);
    }

    pub(super) fn pop(&mut self) {
        if let Some(p) = self.stack.pop() {
            self.pose = p;
        }
    }

    pub(super) fn scale(&mut self, x: f32, y: f32) {
        self.pose[0] *= x;
        self.pose[1] *= y;
    }

    pub(super) fn translate(&mut self, x: f32, y: f32) {
        self.pose[2] += x * self.pose[0];
        self.pose[3] += y * self.pose[1];
    }

    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [self.pose[2] + x * self.pose[0], self.pose[3] + y * self.pose[1]]
    }

    /// `drawImage`: part (u, v, w, h) of a 512 × 512 picture at (x, y), under `scale / 512`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn image(&mut self, texture: &str, x: f32, y: f32, u: f32, v: f32, w: f32, h: f32, scale: f32) {
        self.push();
        self.scale(scale / 512.0, scale / 512.0);
        let [gx, gy] = self.at(x, y);
        let _ = self.draw.sprite(texture, [u, v, w, h], [gx, gy, w * self.pose[0], h * self.pose[1]], None);
        self.pop();
    }

    /// `drawItemStack`: item `id` at (x, y) under `scale`; an id no item has draws nothing (the
    /// original draws air).
    pub(super) fn item(&mut self, id: &str, x: f32, y: f32, scale: f32) {
        self.push();
        self.scale(scale, scale);
        let [gx, gy] = self.at(x, y);
        if let Some(key) = item_key(self.host, id) {
            let _ = self.draw.item(key, [gx, gy], 16.0 * self.pose[0]);
        }
        self.pop();
    }

    /// Scale the glyphs about the same transformed origin as the illustrations.
    fn text(&mut self, text: &str, x: f32, y: f32, argb: u32, shadow: bool) {
        let at = self.at(x, y);
        self.draw.text_scaled(text, at, argb, shadow, self.pose[0]);
    }
}

/// The lines of a kind's spread (`<kind>_<page>.txt`) in the client's language, else English.
/// The language is the options' code (`options.languageCode`, such as `ru_ru`): the lang files'
/// own `language.code` is another form (`rus_RU`) that names no folder.
fn lines(host: &dyn ClientHost, kind: usize, page: i32) -> Arc<[String]> {
    let lang = host.client_session().client_language().unwrap_or_else(|| "en_us".to_string()).to_lowercase();
    let file = format!("{}_{}.txt", KINDS[kind].0, page);
    let mut texts = TEXTS.lock().unwrap_or_else(|p| p.into_inner());
    for l in [lang.as_str(), "en_us"] {
        let name = format!("iceandfire:lang/bestiary/{l}_0/{file}");
        let found = texts
            .entry(name.clone())
            .or_insert_with(|| {
                let id = Identifier::parse(&name).ok()?;
                let bytes = host.resource(PackType::ClientResources, &id)?;
                Some(String::from_utf8_lossy(&bytes).lines().map(|s| s.trim().to_string()).collect())
            })
            .clone();
        if let Some(lines) = found {
            return lines;
        }
    }
    Arc::default()
}

/// `imageFromTxt`: the `<image>`, `<item>`, `<block>` and `<recipe>` lines.
fn from_tags(p: &mut Painter, lines: &[String]) {
    let f = |s: &str| s.parse::<f32>().unwrap_or(0.0);
    for line in lines {
        let inner = |n: usize| line.get(n..line.len().saturating_sub(1)).unwrap_or("");
        if line.contains("<image>") {
            let s: Vec<&str> = inner(8).split(' ').collect();
            if s.len() >= 8 {
                let texture = format!("iceandfire:gui/bestiary/{}", s[0].trim_end_matches(".png"));
                p.push();
                p.image(&texture, f(s[1]), f(s[2]), f(s[3]), f(s[4]), f(s[5]), f(s[6]), f(s[7]) * 512.0);
                p.pop();
            }
        }
        if line.contains("<item>") {
            let s: Vec<&str> = inner(7).split(' ').collect();
            if s.len() >= 5 {
                p.item(s[0], f(s[2]), f(s[3]), f(s[4]) * 2.0);
            }
        }
        if line.contains("<block>") {
            let s: Vec<&str> = inner(8).split(' ').collect();
            if s.len() >= 5 {
                p.item(s[0], f(s[2]), f(s[3]), f(s[4]) * 2.0);
            }
        }
        if line.contains("<recipe>") {
            let s: Vec<&str> = inner(9).split(' ').collect();
            let n = s.len();
            if n < 5 {
                continue;
            }
            let (scale, x, y) = (f(s[n - 1]), f(s[n - 3]), f(s[n - 2]));
            let mut ingredients = [""; 9];
            let mut j = 8usize;
            let mut i = n as i64 - 5;
            while i >= 2 {
                ingredients[j] = s[i as usize];
                if j == 0 {
                    break;
                }
                j -= 1;
                i -= 2;
            }
            recipe(p, s[0], &ingredients, x, y, scale);
        }
    }
}

/// `drawRecipe` (Citadel's): the 3 × 3 grid, the result and the arrow.
fn recipe(p: &mut Painter, result: &str, ingredients: &[&str; 9], x: f32, y: f32, scale: f32) {
    for (i, id) in ingredients.iter().enumerate() {
        p.push();
        p.translate(44.0, 20.0);
        p.translate(x + (i % 3 * 22) as f32 * scale, y + (i / 3 * 22) as f32 * scale);
        p.scale(scale, scale);
        p.item(id, 0.0, 0.0, 1.0);
        p.pop();
    }
    p.push();
    p.translate(40.0, 20.0);
    let fin = scale * 1.5;
    p.translate(x + 70.0 * fin, y + 10.0 * fin);
    p.scale(fin, fin);
    p.item(result, 0.0, 0.0, 1.0);
    p.pop();
    p.push();
    p.translate(x, y);
    p.scale(scale, scale);
    p.translate(37.0, 13.0);
    p.scale(1.5, 1.5);
    p.image(D0, 0.0, 0.0, 389.0, 1.0, 50.0, 50.0, 512.0);
    p.pop();
}

/// `writeFromTxt`: the lines without tags, 20 on the left page and the rest on the right, in the
/// game's font (scaled 0.945 and 5.5 down, as the original does for it); then the title.
fn text(p: &mut Painter, host: &dyn ClientHost, kind: usize, lines: &[String]) {
    let mut n = 0;
    for line in lines {
        if line.contains('<') || line.contains('>') {
            continue;
        }
        p.push();
        p.scale(0.945, 0.945);
        p.translate(0.0, 5.5);
        if n <= 19 {
            p.text(line, 15.0, 20.0 + n as f32 * 10.0, INK, false);
        } else {
            p.text(line, 220.0, (n - 19) as f32 * 10.0, INK, false);
        }
        n += 1;
        p.pop();
    }
    let title = host.translate(&format!("bestiary.{}", KINDS[kind].0)).unwrap_or_default();
    let width = p.draw.text_width(&title);
    let scale = if width <= 100.0 { 2.0 } else { width * 0.0125 };
    let scale = scale.min(190.0 / (10.0 + width));
    p.push();
    p.scale(scale, scale);
    p.text(&title, 10.0, 2.0, TITLE, false);
    p.pop();
}

/// Both the drawing and hit targets use coordinates in the 390 × 245 spread.
struct Layout {
    left: f32,
    top: f32,
    scale: f32,
}

impl Layout {
    fn new([w, h]: [f32; 2]) -> Self {
        let scale = (w / W as f32).min(h / H as f32).clamp(f32::EPSILON, 1.0);
        Self { left: ((w - W as f32 * scale) / 2.0).floor(), top: ((h - H as f32 * scale) / 2.0).floor(), scale }
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
        [self.left + x * self.scale, self.top + y * self.scale, w * self.scale, h * self.scale]
    }

    fn local(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [(x - self.left) / self.scale, (y - self.top) / self.scale]
    }
}

fn inside(m: [f32; 2], x: i32, y: i32, w: i32, h: i32) -> bool {
    m[0] >= x as f32 && m[1] >= y as f32 && m[0] < (x + w) as f32 && m[1] < (y + h) as f32
}

/// Register button `i`'s corner.
fn index_button(i: i32) -> (i32, i32) {
    (15 + (i % 2) * 200, 10 + (i % 10 / 2) * 40)
}

pub fn render(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if !ours(host) {
        return;
    }
    let guard = OPEN.lock().unwrap_or_else(|p| p.into_inner());
    let Some(book) = guard.as_ref() else { return };
    let draw = &mut *event.draw;
    let size = draw.size();
    *SIZE.lock().unwrap_or_else(|p| p.into_inner()) = size;
    let layout = Layout::new(size);
    let mouse = layout.local(event.screen.mouse);
    // `renderBackground`: the world dimmed.
    draw.fill_gradient([0.0, 0.0, size[0], size[1]], 0xC010_1010, 0xD010_1010);
    // The book: 390 × 245 of the texture taken as 390 × 390.
    let _ = draw.sprite(BOOK, [0.0, 0.0, 512.0, H as f32 * 512.0 / W as f32], layout.rect(0.0, 0.0, W as f32, H as f32), None);
    if !book.index
        && let Some(kind) = book.kind
    {
        let lines = lines(host, kind, book.page);
        let mut p = Painter::new(host, &mut *draw, [layout.scale, layout.scale, layout.left, layout.top]);
        from_tags(&mut p, &lines);
        pages::draw(&mut p, kind, book.page, TICKS.load(Ordering::Relaxed));
        text(&mut p, host, kind, &lines);
        // The original draws both page numbers at the same position. Center each in its footer.
        for side in 0..2 {
            let number = (book.page * 2 + 1 + side).to_string();
            let center = W as f32 * (0.25 + side as f32 * 0.5);
            let x = (center - p.draw.text_width(&number) * 0.5).floor();
            p.text(&number, x, 218.0, INK, false);
        }
    }
    // `ChangePageButton`s: 23 × 10, the left one 13 lower on the sheet, 23 across under the mouse.
    for (x, right) in [(15, false), (357, true)] {
        let y = 215;
        let u = if inside(mouse, x, y, 23, 10) { 23.0 } else { 0.0 };
        let v = if right { 64.0 } else { 77.0 };
        let _ = draw.sprite(WIDGETS, [u, v, 23.0, 10.0], layout.rect(x as f32, y as f32, 23.0, 10.0), None);
    }
    // `IndexPageButton`s: the register's spread, 160 × 32, the name centred on parchment.
    if book.index {
        for (i, &kind) in book.kinds.iter().enumerate() {
            let i = i as i32;
            if i < 10 * book.index_page || i >= 10 * (book.index_page + 1) {
                continue;
            }
            let (x, y) = index_button(i);
            let v = if inside(mouse, x, y, 160, 32) { 32.0 } else { 0.0 };
            let _ = draw.sprite(WIDGETS, [0.0, v, 160.0, 32.0], layout.rect(x as f32, y as f32, 160.0, 32.0), None);
            let label = host.translate(&format!("bestiary.{}", KINDS[kind].0)).unwrap_or_default();
            let width = draw.text_width(&label);
            let scale = (150.0 / width.max(1.0)).min(1.0);
            let left = (x + 80) as f32 - (width * scale * 0.5).floor();
            let [tx, ty, ..] = layout.rect(left, (y + 12) as f32, 0.0, 0.0);
            draw.text_scaled(&label, [tx, ty], INK, false, scale * layout.scale);
        }
    }
}

fn turn(host: &dyn ClientHost) {
    let _ = host.play_local_sound(&SoundPlay::ui(PAGE_SOUND), 0);
}

/// The buttons' `onPress`, in the order the original adds them: back, on, then the register's.
pub fn click(host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
    if !ours(host) || event.button != 0 {
        return Flow::Continue;
    }
    let mut guard = OPEN.lock().unwrap_or_else(|p| p.into_inner());
    let Some(book) = guard.as_mut() else { return Flow::Continue };
    let layout = Layout::new(*SIZE.lock().unwrap_or_else(|p| p.into_inner()));
    let mouse = layout.local(event.screen.mouse);
    if inside(mouse, 15, 215, 23, 10) {
        if book.index {
            if book.index_page > 0 {
                book.index_page -= 1;
                turn(host);
            }
        } else if book.kind.is_some() {
            if book.page > 0 {
                book.page -= 1;
                turn(host);
            } else {
                book.index = true;
            }
        }
        return Flow::Cancel;
    }
    if inside(mouse, 357, 215, 23, 10) {
        if book.index {
            if book.index_page < book.index_total - 1 {
                book.index_page += 1;
                turn(host);
            }
        } else if let Some(kind) = book.kind
            && book.page < KINDS[kind].1
        {
            book.page += 1;
            turn(host);
        }
        return Flow::Cancel;
    }
    if book.index {
        for (i, &kind) in book.kinds.clone().iter().enumerate() {
            let i = i as i32;
            if i < 10 * book.index_page || i >= 10 * (book.index_page + 1) {
                continue;
            }
            let (x, y) = index_button(i);
            if inside(mouse, x, y, 160, 32) {
                turn(host);
                book.index = false;
                book.page = 0;
                book.kind = Some(kind);
                return Flow::Cancel;
            }
        }
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_and_index_stay_visible_and_clickable_at_large_gui_scales() {
        for size in [[320.0, 240.0], [426.0, 240.0], [576.0, 360.0], [854.0, 480.0]] {
            let layout = Layout::new(size);
            let targets = (0..10).map(|i| {
                let (x, y) = index_button(i);
                (x, y, 160, 32)
            }).chain([(15, 215, 23, 10), (357, 215, 23, 10)]);
            for (x, y, w, h) in targets {
                let [left, top, width, height] = layout.rect(x as f32, y as f32, w as f32, h as f32);
                assert!(left >= 0.0 && top >= 0.0 && left + width <= size[0] && top + height <= size[1]);
                let click = layout.local([left + width * 0.5, top + height * 0.5]);
                assert!(inside(click, x, y, w, h));
            }
        }
    }
}
