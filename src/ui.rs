use super::*;
pub const SIDE: i32 = 208;
pub const ROW: i32 = 41;
pub const TOP: i32 = 187;
pub const BG: u32 = 0x14171c;
pub const EDIT: u32 = 0x242931;
pub const TEXT: u32 = 0xf1f4f8;
const LOW: u32 = 0x9daaba;
const LINE: u32 = 0x2b3039;
const MINT: u32 = 0x58dfac;
const LEFT: u32 = 0x1b1f26;
const GRAY: u32 = 0x788598;
const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;
pub const LIMITS: [u64; 7] = [0, MB, 100 * MB, GB, 10 * GB, 50 * GB, 100 * GB];
pub fn bytes(n: u64) -> String {
    let mut x = n as f64;
    let mut i = 0;
    while x >= 1024. {
        x /= 1024.;
        i += 1;
    }
    let s = if x.fract() == 0. || x >= 100. {
        format!("{x:.0}")
    } else {
        format!("{x:.1}")
    };
    format!(
        "{} {}",
        s.replace('.', ","),
        ["Б", "КБ", "МБ", "ГБ", "ТБ", "ПБ", "ЭБ"][i]
    )
}
fn mix(a: u32, b: u32, t: f64) -> u32 {
    let mut c = 0;
    for n in [0, 8, 16] {
        let x = ((a >> n) & 255) as f64;
        let y = ((b >> n) & 255) as f64;
        c |= ((x + (y - x) * t).round() as u32) << n;
    }
    c
}
fn heat(t: f64) -> u32 {
    if t < 0.5 {
        mix(0x48de97, 0xffcf55, t * 2.)
    } else {
        mix(0xffcf55, 0xff6669, (t - 0.5) * 2.)
    }
}
fn ratio(n: u64, limit: u64) -> f64 {
    (n as f64 / limit.max(1) as f64).min(1.)
}
impl App {
    pub fn visible(&self) -> usize {
        ((self.b - TOP - 38) / ROW).max(1) as usize
    }
    fn side_items(&self) -> Vec<i32> {
        let mut y = 147;
        let mut disk = false;
        self.places
            .iter()
            .map(|p| {
                if !disk && p.space.is_some() {
                    disk = true;
                    y += 40;
                }
                let top = y;
                y += if disk { 60 } else { 34 };
                top
            })
            .collect()
    }
    pub fn max_side(&self) -> usize {
        (self.side_items().last().copied().unwrap_or(0) + 60 - (self.b - 102)).max(0) as usize
    }
    pub fn thumb(&self) -> (i32, i32) {
        let n = self.visible();
        let full = n as i32 * ROW;
        let len = ((full as usize * n / self.order.len().max(n)) as i32).max(24);
        let top = (full - len) as usize * self.offset / self.order.len().saturating_sub(n).max(1);
        (TOP + top as i32, len)
    }
    fn cols(&self) -> [i32; 5] {
        [
            SIDE + 20,
            self.w - 418,
            self.w - 288,
            self.w - 188,
            self.w - 22,
        ]
    }
    pub fn hit(&self, x: i32, y: i32) -> Hit {
        if x < SIDE {
            if (65..105).contains(&y) {
                return Hit::Pick;
            }
            if y >= self.b - 101 {
                return Hit::Scale;
            }
            if y >= 115 {
                for (i, t) in self.side_items().iter().enumerate() {
                    let d = y + self.side_scroll as i32 - t;
                    if d >= 0
                        && d < if self.places[i].space.is_some() {
                            56
                        } else {
                            33
                        }
                    {
                        return Hit::Place(i);
                    }
                }
            }
            return Hit::None;
        }
        if (12..54).contains(&y) {
            if (SIDE + 10..SIDE + 138).contains(&x) {
                return [Hit::Back, Hit::Forward, Hit::Up, Hit::Reload]
                    [((x - SIDE - 10) / 32) as usize];
            }
            if x > self.w - 52 && !self.query.is_empty() {
                return Hit::Clear;
            }
        }
        if (87..124).contains(&y) && (self.w - 164..self.w - 22).contains(&x) {
            return Hit::Reveal;
        }
        if (87..124).contains(&y)
            && (self.w - 297..self.w - 174).contains(&x)
            && self
                .selected
                .is_some_and(|i| matches!(self.entries[i].tag, 'F' | 'D'))
        {
            return Hit::Delete;
        }
        if (TOP - 34..TOP).contains(&y) {
            for (i, pair) in self.cols().windows(2).enumerate() {
                if x >= pair[0] && x < pair[1] {
                    return Hit::Sort(i as u8);
                }
            }
        }
        if y >= TOP && y < TOP + ROW * self.visible() as i32 {
            if x >= self.w - 19 && self.order.len() > self.visible() {
                return Hit::Scroll;
            }
            let n = self.offset + ((y - TOP) / ROW) as usize;
            if let Some(i) = self.order.get(n) {
                return Hit::Row(*i);
            }
        }
        if self.rx.is_some() && y >= self.b - 37 && x > self.w - 128 {
            return Hit::Stop;
        }
        Hit::None
    }
    fn sidebar(&self, c: &Canvas) {
        let b = self.b;
        let hover = self.hover;
        c.rect(0, 0, SIDE, b + 2, LEFT, 0);
        c.rect(SIDE - 1, 0, 1, b, LINE, 0);
        for (i, clr) in [MINT, 0xffca58, 0xff706e].into_iter().enumerate() {
            c.rect(
                21 + i as i32 * 8,
                31 - i as i32 * 6,
                5,
                11 + i as i32 * 6,
                clr,
                2,
            );
        }
        c.text(54, 13, 145, 38, "DiskFlow", 5, TEXT, 0);
        c.rect(
            15,
            65,
            SIDE - 30,
            39,
            if hover == Hit::Pick { 0x7aecbe } else { MINT },
            8,
        );
        c.text(29, 65, 22, 39, "\u{e8e5}", 6, 0x142c27, 1);
        c.text(59, 65, 130, 39, "Открыть папку", 1, 0x102923, 0);
        c.clip(0, 115, SIDE - 2, b - 217);
        let offset = self.side_scroll as i32;
        c.text(22, 115 - offset, 170, 30, "БЫСТРЫЙ ДОСТУП", 3, GRAY, 0);
        let mut disks = false;
        for (i, top) in self.side_items().iter().enumerate() {
            let y = top - offset;
            let p = &self.places[i];
            if !disks && p.space.is_some() {
                disks = true;
                c.text(22, y - 35, 170, 29, "ДИСКИ", 3, GRAY, 0);
            }
            let active = self.root == p.path;
            if active || hover == Hit::Place(i) {
                c.rect(
                    12,
                    y,
                    183,
                    if disks { 56 } else { 32 },
                    if active { 0x233933 } else { LINE },
                    7,
                );
            }
            let col = if active { MINT } else { LOW };
            c.text(21, y, 23, 32, p.icon, 6, col, 1);
            c.text(
                55,
                y,
                137,
                32,
                &p.label,
                0,
                if active { MINT } else { TEXT },
                0,
            );
            if let Some((free, total)) = p.space {
                if total == 0 {
                    continue;
                }
                let fill = 1. - ratio(free, total);
                c.text(102, y, 81, 32, &bytes(total), 2, LOW, 2);
                c.rect(23, y + 31, 158, 4, 0x363f4b, 2);
                c.rect(23, y + 31, (158. * fill) as i32, 4, heat(fill), 2);
                c.text(
                    23,
                    y + 36,
                    166,
                    19,
                    &format!("Свободно {}", bytes(free)),
                    2,
                    LOW,
                    0,
                );
            }
        }
        c.unclip();
        if self.max_side() > 0 {
            let space = b - 217;
            let len = (space * space / (self.max_side() as i32 + space)).max(20);
            c.rect(
                SIDE - 6,
                115 + (space - len) * offset / self.max_side() as i32,
                3,
                len,
                0x4b5666,
                1,
            );
        }
        c.rect(0, b - 102, SIDE, 1, LINE, 0);
        if hover == Hit::Scale {
            c.rect(10, b - 94, 188, 86, LINE, 8);
        }
        c.text(21, b - 91, 142, 22, "Полная заливка", 2, LOW, 0);
        c.text(
            21,
            b - 70,
            150,
            26,
            if self.scale == 0 {
                "По максимуму".into()
            } else {
                bytes(LIMITS[self.scale])
            }
            .as_str(),
            1,
            TEXT,
            0,
        );
        c.text(157, b - 71, 29, 27, "\u{e70d}", 6, LOW, 1);
        for x in 0..165 {
            c.rect(21 + x, b - 36, 1, 5, heat(x as f64 / 164.), 0);
        }
        c.text(21, b - 29, 74, 23, "Мало", 2, LOW, 0);
        c.text(113, b - 29, 73, 23, "Много", 2, LOW, 2);
    }

    pub fn paint(&self, c: &Canvas) {
        let w = self.w;
        let b = self.b;
        let l = SIDE + 20;
        let width = w - 22 - l;
        c.rect(0, 0, w + 2, b + 2, BG, 0);
        self.sidebar(c);
        for (i, (glyph, action, on)) in [
            ("\u{e72b}", Hit::Back, !self.back.is_empty()),
            ("\u{e72a}", Hit::Forward, !self.forward.is_empty()),
            ("\u{e74a}", Hit::Up, self.root.parent().is_some()),
            ("\u{e72c}", Hit::Reload, true),
        ]
        .into_iter()
        .enumerate()
        {
            let x = SIDE + 10 + 32 * i as i32;
            if self.hover == action && on {
                c.rect(x, 17, 31, 33, LINE, 6);
            }
            c.text(x, 15, 32, 36, glyph, 6, if on { TEXT } else { 0x515b69 }, 1);
        }
        c.rect(SIDE + 140, 14, w - SIDE - 377, 38, EDIT, 8);
        c.text(SIDE + 147, 14, 23, 38, "\u{e8b7}", 6, LOW, 1);
        c.rect(w - 227, 14, 205, 38, EDIT, 8);
        c.text(w - 219, 14, 23, 38, "\u{e721}", 6, LOW, 1);
        if !self.query.is_empty() {
            c.text(w - 54, 14, 32, 38, "\u{e711}", 6, LOW, 1);
        }
        c.rect(SIDE, 66, w - SIDE, 1, LINE, 0);
        let title = self
            .places
            .iter()
            .find(|p| p.path == self.root)
            .map(|p| p.label.clone())
            .unwrap_or_else(|| {
                self.root
                    .file_name()
                    .unwrap_or(self.root.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            });
        c.text(l, 77, width - 320, 37, &title, 4, TEXT, 0);
        let folders = self.entries.iter().filter(|e| e.tag == 'D').count();
        let partial = self.stopped || self.missed + self.total.errors + self.total.links > 0;
        let summary = if !self.error.is_empty() {
            "—".into()
        } else {
            format!(
                "{}{}",
                if partial || self.rx.is_some() {
                    "≥ "
                } else {
                    ""
                },
                bytes(self.total.bytes)
            )
        };
        let sub = format!(
            "{summary}    •    Папок: {folders}    •    Всего файлов: {}",
            self.total.files
        );
        c.text(l, 113, width - 290, 22, &sub, 2, LOW, 0);
        let can_delete = self
            .selected
            .is_some_and(|i| matches!(self.entries[i].tag, 'F' | 'D'));
        let tint = if can_delete { 0xffabab } else { GRAY };
        let bg = if !can_delete {
            LEFT
        } else if self.hover == Hit::Delete {
            0x633338
        } else {
            0x43272e
        };
        c.rect(w - 297, 87, 123, 37, bg, 8);
        c.text(w - 288, 87, 23, 37, "\u{e74d}", 6, tint, 1);
        c.text(w - 259, 87, 81, 37, "В Корзину", 1, tint, 0);
        c.rect(
            w - 164,
            87,
            142,
            37,
            if self.hover == Hit::Reveal {
                0x384350
            } else {
                EDIT
            },
            8,
        );
        c.text(w - 154, 87, 23, 37, "\u{e8a7}", 6, MINT, 1);
        c.text(w - 124, 87, 100, 37, "В Проводник", 1, TEXT, 0);
        let cols = self.cols();
        c.rect(l, 148, width, 1, LINE, 0);
        for (i, label) in ["Имя", "Размер", "Файлов", "Изменено"].iter().enumerate()
        {
            let active = i == self.sort as usize;
            let col = if active {
                MINT
            } else if self.hover == Hit::Sort(i as u8) {
                TEXT
            } else {
                LOW
            };
            let text = format!(
                "{}{}",
                label,
                if active {
                    if self.desc { "  ↓" } else { "  ↑" }
                } else {
                    ""
                }
            );
            c.text(
                cols[i] + 12,
                151,
                cols[i + 1] - cols[i] - 25,
                31,
                &text,
                3,
                col,
                if i == 0 { 0 } else { 2 },
            );
        }
        let limit = if self.scale == 0 {
            self.entries
                .iter()
                .filter(|e| e.tag == 'D')
                .map(|e| e.size.bytes)
                .max()
                .unwrap_or(0)
        } else {
            LIMITS[self.scale]
        };
        for (row, &i) in self
            .order
            .iter()
            .skip(self.offset)
            .take(self.visible())
            .enumerate()
        {
            let e = &self.entries[i];
            let y = TOP + row as i32 * ROW;
            let sel = self.selected == Some(i);
            let hover = self.hover == Hit::Row(i);
            let folder = e.tag == 'D';
            let frac = ratio(e.size.bytes, limit);
            let hue = if folder { heat(frac) } else { LOW };
            let base = if sel {
                0x323f50
            } else if hover {
                0x292f38
            } else {
                0x1d2128
            };
            if sel {
                c.rect(l - 1, y - 1, width + 2, ROW - 2, 0x93a7bd, 7);
            }
            c.rect(l, y, width, ROW - 4, base, 6);
            if folder {
                let fill = (frac * width as f64).round() as i32;
                if fill > 3 {
                    c.clip(l, y, fill, ROW - 4);
                    c.rect(
                        l,
                        y,
                        width,
                        ROW - 4,
                        mix(base, hue, if sel { 0.31 } else { 0.23 }),
                        6,
                    );
                    c.unclip();
                }
                c.rect(l, y + 4, 4, ROW - 12, hue, 2);
                c.rect(l + 14, y + 11, 9, 5, 0xe7a33c, 2);
                c.rect(l + 14, y + 13, 19, 13, 0xefac45, 2);
                c.rect(l + 14, y + 15, 19, 11, 0xffce69, 2);
            } else {
                c.text(
                    l + 10,
                    y,
                    27,
                    ROW - 4,
                    if e.tag == 'L' { "\u{e71b}" } else { "\u{e7c3}" },
                    7,
                    LOW,
                    1,
                );
            }
            c.text(
                l + 44,
                y,
                cols[1] - l - 53,
                ROW - 4,
                &e.name,
                if folder { 1 } else { 0 },
                TEXT,
                0,
            );
            let missing = e.size.links + e.size.errors > 0;
            let s = match e.tag {
                'L' => "Ссылка".into(),
                'X' => "Нет доступа".into(),
                _ if !e.done && self.stopped => "Прервано".into(),
                _ if !e.done && e.size.bytes == 0 => "Считаю…".into(),
                _ if missing && e.size.files == 0 => "Неполно".into(),
                _ => format!(
                    "{}{}",
                    if missing || !e.done { "≥ " } else { "" },
                    bytes(e.size.bytes)
                ),
            };
            c.text(
                cols[1],
                y,
                cols[2] - cols[1] - 13,
                ROW - 4,
                &s,
                1,
                if folder {
                    mix(hue, 0xffffff, 0.24)
                } else {
                    TEXT
                },
                2,
            );
            c.text(
                cols[2],
                y,
                cols[3] - cols[2] - 13,
                ROW - 4,
                &if folder {
                    format!(
                        "{}{}",
                        if !e.done || missing { "≥ " } else { "" },
                        e.size.files
                    )
                } else {
                    "—".into()
                },
                0,
                0xc4ccd6,
                2,
            );
            c.text(
                cols[3],
                y,
                cols[4] - cols[3] - 13,
                ROW - 4,
                &date(e.time),
                2,
                0xc0cad6,
                2,
            );
        }
        if self.order.is_empty() {
            let msg = if !self.error.is_empty() {
                &self.error
            } else if self.rx.is_some() {
                "Читаю папку…"
            } else if self.stopped {
                "Подсчёт остановлен"
            } else if !self.query.is_empty() {
                "Совпадений нет"
            } else {
                "Папка пуста"
            };
            c.text(l, TOP + 42, width, 46, msg, 1, LOW, 1);
        }
        if self.visible() < self.order.len() {
            let (top, len) = self.thumb();
            c.rect(w - 14, TOP, 6, ROW * self.visible() as i32, EDIT, 3);
            c.rect(
                w - 14,
                top,
                6,
                len,
                if self.hover == Hit::Scroll {
                    LOW
                } else {
                    0x566172
                },
                3,
            );
        }
        c.rect(SIDE, b - 37, w - SIDE, 1, LINE, 0);
        let mut status = if !self.error.is_empty() {
            "Не удалось открыть папку".into()
        } else if self.stopped {
            "Подсчёт остановлен".into()
        } else if self.rx.is_some() {
            "Подсчёт…".into()
        } else if partial {
            "Неполные данные".into()
        } else {
            "Готово".to_owned()
        };
        if partial {
            status.push_str(&format!(
                "    •    Ошибок: {}    •    Пропущено ссылок: {}",
                self.total.errors + self.missed,
                self.total.links
            ));
        } else {
            status.push_str(&format!("    •    Объектов: {}", self.order.len()));
        }
        if let Some(i) = self.selected {
            status.push_str(&format!("    •    {}", self.entries[i].name));
        } else if !self.notice.is_empty() {
            status = self.notice.clone();
        }
        c.rect(
            l,
            b - 22,
            8,
            8,
            if partial || !self.error.is_empty() {
                0xffc35e
            } else {
                MINT
            },
            4,
        );
        c.text(l + 16, b - 36, width - 205, 36, &status, 2, LOW, 0);
        c.text(
            w - 204,
            b - 36,
            182,
            36,
            if self.rx.is_some() {
                "Остановить"
            } else if self.selected.is_some() {
                "Del  В Корзину     ПКМ  Меню"
            } else {
                "F5  Обновить     Ctrl+F  Поиск"
            },
            2,
            if self.rx.is_some() { MINT } else { LOW },
            2,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale() {
        assert_eq!(ratio(0, 100), 0.);
        assert_eq!(ratio(50, 100), 0.5);
        assert_eq!(ratio(120, 100), 1.);
        assert_eq!(heat(0.), 0x48de97);
        assert_eq!(heat(0.5), 0xffcf55);
        assert_eq!(heat(1.), 0xff6669);
        assert_eq!(bytes(GB + GB / 2), "1,5 ГБ");
    }
}
