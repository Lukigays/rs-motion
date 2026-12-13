//! SVG-style path data parser ("d" attribute subset).
//!
//! Supports M/m, L/l, H/h, V/v, C/c, Q/q, Z/z with absolute and relative
//! coordinates. This mirrors the `CubicBSpline*` / drawing-element vocabulary
//! recovered from the audited app, in a form both humans and agents can emit.

use tiny_skia::{Path, PathBuilder};

pub fn parse(d: &str) -> Result<Path, String> {
    let mut pb = PathBuilder::new();
    let mut tokens = Lexer::new(d);
    let mut cur = (0.0f32, 0.0f32);
    let mut start = (0.0f32, 0.0f32);
    let mut last_cmd = ' ';

    while let Some(cmd) = tokens.next_command()? {
        let rel = cmd.is_ascii_lowercase();
        let c = cmd.to_ascii_uppercase();
        match c {
            'M' => {
                let (x, y) = tokens.point(rel, cur)?;
                pb.move_to(x, y);
                cur = (x, y);
                start = (x, y);
                // implicit lineto for subsequent coordinate pairs
                while tokens.peek_number() {
                    let (x, y) = tokens.point(rel, cur)?;
                    pb.line_to(x, y);
                    cur = (x, y);
                }
            }
            'L' => loop {
                let (x, y) = tokens.point(rel, cur)?;
                pb.line_to(x, y);
                cur = (x, y);
                if !tokens.peek_number() {
                    break;
                }
            },
            'H' => loop {
                let x = tokens.number()? + if rel { cur.0 } else { 0.0 };
                pb.line_to(x, cur.1);
                cur.0 = x;
                if !tokens.peek_number() {
                    break;
                }
            },
            'V' => loop {
                let y = tokens.number()? + if rel { cur.1 } else { 0.0 };
                pb.line_to(cur.0, y);
                cur.1 = y;
                if !tokens.peek_number() {
                    break;
                }
            },
            'C' => loop {
                let (x1, y1) = tokens.point(rel, cur)?;
                let (x2, y2) = tokens.point(rel, cur)?;
                let (x, y) = tokens.point(rel, cur)?;
                pb.cubic_to(x1, y1, x2, y2, x, y);
                cur = (x, y);
                if !tokens.peek_number() {
                    break;
                }
            },
            'Q' => loop {
                let (x1, y1) = tokens.point(rel, cur)?;
                let (x, y) = tokens.point(rel, cur)?;
                pb.quad_to(x1, y1, x, y);
                cur = (x, y);
                if !tokens.peek_number() {
                    break;
                }
            },
            'Z' => {
                pb.close();
                cur = start;
            }
            other => return Err(format!("unsupported path command '{other}'")),
        }
        last_cmd = c;
    }
    let _ = last_cmd;
    pb.finish()
        .ok_or_else(|| "path produced no geometry".to_string())
}

struct Lexer<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Lexer<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            s: s.as_bytes(),
            i: 0,
        }
    }

    fn skip_sep(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b',' | b'\t' | b'\n' | b'\r')
        {
            self.i += 1;
        }
    }

    fn next_command(&mut self) -> Result<Option<char>, String> {
        self.skip_sep();
        if self.i >= self.s.len() {
            return Ok(None);
        }
        let c = self.s[self.i] as char;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            Ok(Some(c))
        } else {
            Err(format!("expected path command at offset {}", self.i))
        }
    }

    fn peek_number(&mut self) -> bool {
        self.skip_sep();
        self.i < self.s.len()
            && (self.s[self.i] == b'-'
                || self.s[self.i] == b'+'
                || self.s[self.i].is_ascii_digit()
                || self.s[self.i] == b'.')
    }

    fn number(&mut self) -> Result<f32, String> {
        self.skip_sep();
        let start = self.i;
        if self.i < self.s.len() && (self.s[self.i] == b'-' || self.s[self.i] == b'+') {
            self.i += 1;
        }
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c.is_ascii_digit() || c == b'.' || c == b'e' || c == b'E' {
                self.i += 1;
                if (c == b'e' || c == b'E')
                    && self.i < self.s.len()
                    && (self.s[self.i] == b'-' || self.s[self.i] == b'+')
                {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
        let raw = std::str::from_utf8(&self.s[start..self.i]).map_err(|e| e.to_string())?;
        raw.parse::<f32>()
            .map_err(|_| format!("invalid number '{raw}' at offset {start}"))
    }

    fn point(&mut self, rel: bool, cur: (f32, f32)) -> Result<(f32, f32), String> {
        let x = self.number()?;
        let y = self.number()?;
        Ok(if rel { (cur.0 + x, cur.1 + y) } else { (x, y) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_triangle() {
        let p = parse("M 0 0 L 100 0 L 50 100 Z").unwrap();
        let b = p.bounds();
        assert_eq!(b.x(), 0.0);
        assert_eq!(b.width(), 100.0);
    }

    #[test]
    fn parses_relative_and_curves() {
        assert!(parse("M10 10 h80 v80 h-80 z").is_ok());
        assert!(parse("M 0 0 C 20 -40 80 -40 100 0 Q 50 60 0 0 Z").is_ok());
    }

    #[test]
    fn star_shape_valid() {
        // A 5-point star via cubic smoothing (exercises many segments).
        let d = "M 0 -100 C 10 -100 20 -90 25 -80 C 40 -70 60 -65 75 -62 C 65 -50 65 -35 70 -20 \
                 C 60 -25 45 -25 30 -15 C 15 -25 0 -25 -10 -20 C -5 -35 -5 -50 -15 -62 \
                 C -40 -65 -60 -70 -75 -80 C -20 -90 -10 -100 0 -100 Z";
        let p = parse(d).unwrap();
        assert!(p.bounds().width() > 100.0);
    }

    #[test]
    fn rejects_unknown_command() {
        assert!(parse("M 0 0 X 10 10").is_err());
    }
}
