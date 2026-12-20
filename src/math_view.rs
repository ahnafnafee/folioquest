use crate::{Reader, model::FONTS};
use rune::{El, Pixels, TextStyle, el};
use std::{cell::RefCell, collections::VecDeque, ops::Range};

struct Equation<'a> {
    range: Range<usize>,
    source: &'a str,
    display: bool,
}

fn escaped(s: &str, i: usize) -> bool {
    s.as_bytes()[..i]
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count()
        % 2
        == 1
}

fn equations(s: &str) -> Vec<Equation<'_>> {
    let mut out = Vec::new();
    let mut pos = 0;
    while out.len() < 24
        && let Some(offset) = s[pos..].find(['$', '\\'])
    {
        let i = pos + offset;
        pos = i + 1;
        if escaped(s, i) {
            continue;
        }
        let Some((open, close)) = [("$$", "$$"), ("$", "$"), (r"\[", r"\]"), (r"\(", r"\)")]
            .into_iter()
            .find(|(open, _)| s[i..].starts_with(open))
        else {
            continue;
        };
        pos = i + open.len();
        let Some(end) = s[pos..]
            .match_indices(close)
            .map(|(k, _)| pos + k)
            .take_while(|&k| k - pos <= 2048)
            .find(|&k| !escaped(s, k))
        else {
            continue;
        };
        let raw = &s[pos..end];
        let source = raw.trim();
        if source.is_empty()
            || source.chars().count() > 512
            || open == "$"
                && (raw != source
                    || raw.contains('\n')
                    || raw.chars().all(|c| c.is_ascii_digit() || " .,".contains(c)))
        {
            continue;
        }
        pos = end + close.len();
        out.push(Equation {
            range: i..pos,
            source,
            display: open == "$$" || open == r"\[",
        });
    }
    if out.is_empty()
        && s.contains(['\\', '^', '_'])
        && !s.contains('$')
        && !s.contains("://")
        && s.len() <= 512
    {
        let line = s.trim();
        let command = line
            .strip_prefix('\\')
            .unwrap_or("")
            .split(|c: char| !c.is_ascii_alphabetic())
            .next()
            .unwrap_or("");
        let assignment = line.split_once('=').is_some_and(|(left, right)| {
            let left = left.trim().as_bytes();
            let variable = matches!(left,[c] if c.is_ascii_alphabetic())
                || matches!(left,[c,b'_',i] if c.is_ascii_alphabetic()&&i.is_ascii_alphanumeric());
            let tight: Vec<_> = right.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
            let simple = line.contains(['^', '_'])
                && !line.ends_with('.')
                && !tight.windows(3).any(|seq| {
                    seq[0].is_ascii_digit()
                        && seq[1].is_ascii_alphabetic()
                        && seq[2].is_ascii_alphabetic()
                })
                && right
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || " {}()^_+-*/.".contains(c))
                && !right
                    .as_bytes()
                    .windows(3)
                    .any(|w| w.iter().all(u8::is_ascii_alphabetic));
            variable && (right.contains('\\') || simple)
        });
        if (assignment
            || matches!(
                command,
                "frac"
                    | "tfrac"
                    | "dfrac"
                    | "sqrt"
                    | "sum"
                    | "prod"
                    | "int"
                    | "lim"
                    | "begin"
                    | "left"
                    | "vec"
                    | "mathbf"
                    | "mathbb"
                    | "binom"
                    | "sin"
                    | "cos"
                    | "log"
                    | "exp"
            ))
            && !line
                .split_whitespace()
                .any(|w| w.len() > 2 && w.chars().all(|c| c.is_ascii_alphabetic()))
        {
            out.push(Equation {
                range: 0..s.len(),
                source: line,
                display: true,
            });
        }
    }
    out
}

struct Cached {
    key: (String, u32, u32),
    pixels: Option<(Pixels, f32, f32)>,
}
thread_local! {
    static CACHE:RefCell<VecDeque<Cached>>=const{RefCell::new(VecDeque::new())};
}

// A repaint should not reparse TeX. Bound both successful and failed entries.
fn image(source: &str, size: f32, ink: u32) -> Option<(El, f32)> {
    let px = (size * 2.).round().clamp(8., 96.) as u32;
    CACHE.with_borrow_mut(|cache| {
        let key = (source.to_owned(), px, ink);
        let entry = if let Some(i) = cache.iter().position(|c| c.key == key) {
            cache.remove(i)?
        } else {
            let pixels = folioquest_math::render(source, px, ink).map(|f| {
                let scale = size / px as f32;
                (
                    Pixels::from_rgba(f.width, f.height, f.rgba),
                    f.width as f32 * scale,
                    f.height as f32 * scale,
                )
            });
            Cached { key, pixels }
        };
        cache.push_front(entry);
        let mut bytes = 0;
        let keep = cache
            .iter()
            .take(32)
            .take_while(|e| {
                bytes += e.pixels.as_ref().map_or(0, |(p, _, _)| p.rgba().len());
                bytes <= 16 * 1024 * 1024
            })
            .count();
        cache.truncate(keep);
        let (pixels, w, h) = cache.front()?.pixels.as_ref()?;
        Some((
            el().pixels(pixels)
                .size(*w, *h)
                .shrink_by(0.)
                .label(source.to_owned()),
            *w,
        ))
    })
}

impl Reader {
    pub(crate) fn typeset(&self, s: &str, ink: u32, size: f32, width: f32) -> Option<El> {
        let parts = equations(s);
        if parts.is_empty() {
            return None;
        }
        let prose = |value: &str| {
            rune::text(value.to_owned())
                .font(
                    TextStyle::new(size, 400.)
                        .family(rune::Family::Named(FONTS[self.s.font]))
                        .lh(size * self.s.space as f32 / 10.),
                )
                .color(rune::Color::srgb(ink))
                .wrap_anywhere()
                .min_w(0.)
        };
        let mut column = rune::col().gap(6.).w_full().min_w(0.);
        let flow = || {
            rune::row()
                .flex_wrap()
                .w_full()
                .items_center()
                .gap(size * 0.19)
        };
        let mut line = flow();
        let mut has_line = false;
        let mut pos = 0;
        let mut rendered = false;
        for eq in parts {
            let Some((item, w)) = image(eq.source, size, ink) else {
                continue;
            };
            rendered = true;
            let suffix = &s[eq.range.end..];
            let punctuation = &suffix[..suffix.len()
                - suffix
                    .trim_start_matches([',', '.', ':', ';', '!', '?'])
                    .len()];
            let item = if punctuation.is_empty() {
                item
            } else {
                rune::row()
                    .items_center()
                    .child(item)
                    .child(prose(punctuation))
            };
            let before = &s[pos..eq.range.start];
            let block = eq.display
                || w > width * 0.7
                || before.trim().is_empty() && s[eq.range.end..].trim().is_empty();
            if block && !has_line {
                if !before.trim().is_empty() {
                    column = column.child(prose(before.trim()))
                }
            } else {
                for word in before.split_whitespace() {
                    line = line.child(prose(word));
                    has_line = true;
                }
            }
            if block {
                if has_line {
                    column = column.child(line);
                    line = flow();
                    has_line = false
                }
                let holder = rune::row().w_full().shrink_by(0.);
                column = column.child(
                    if w > width {
                        holder.scroll_x()
                    } else {
                        holder.justify_center()
                    }
                    .child(item),
                );
            } else {
                line = line.child(item);
                has_line = true;
            }
            pos = eq.range.end + punctuation.len();
        }
        if !rendered {
            return None;
        }
        if has_line {
            for word in s[pos..].split_whitespace() {
                line = line.child(prose(word))
            }
            column = column.child(line);
        } else if !s[pos..].trim().is_empty() {
            column = column.child(prose(s[pos..].trim()))
        }
        Some(column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        let s = r"β costs $5 and $10. Now \(x_i\) and $y^2$ then \[\sqrt{2}\] and $$z$$.";
        let parts = equations(s);
        assert_eq!(
            parts.iter().map(|q| q.source).collect::<Vec<_>>(),
            ["x_i", "y^2", r"\sqrt{2}", "z"]
        );
        assert_eq!(equations(r"\frac{1}{2}").len(), 1);
        assert_eq!(equations("E = mc^2").len(), 1);
        assert_eq!(equations("x_i = y^2").len(), 1);
        for plain in [
            "v = 3 km^2",
            "x = file_name",
            "a = so many x^2 terms",
            r"cost \$5",
            r"hello \(unfinished",
            "Price $42.50$",
            "C:\\Windows\\Temp",
            "β ± 0.5",
        ] {
            assert!(equations(plain).is_empty())
        }
    }
    #[test]
    fn actual_math() {
        for latex in [
            r"\frac{x\cdot y}{\|x\|\|y\|}",
            r"\sqrt{x^2+y^2}",
            r"\sum_{i=1}^{n} x_i",
            r"\begin{pmatrix}1 & 2 \\ 3 & 4\end{pmatrix}",
        ] {
            for color in [0x172820, 0xe1eee3] {
                let f = folioquest_math::render(latex, 48, color).expect(latex);
                assert!(f.height > 40 && f.width > 25);
                assert!(f.rgba.chunks_exact(4).any(|p| p[3] == 0));
                assert!(
                    f.rgba
                        .chunks_exact(4)
                        .any(|p| p[3] == 255 && p[0].abs_diff((color >> 16) as u8) <= 1)
                );
            }
        }
        for raw in [r"\badcommand{a}", r"\frac{", &"x".repeat(513)] {
            assert!(folioquest_math::render(raw, 40, 0).is_none());
        }
    }
}
