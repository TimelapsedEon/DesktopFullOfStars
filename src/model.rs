use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub enum Kind {
    File,
    Folder,
    Command,
    Container,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Star {
    pub kind: Kind,
    pub name: String,
    pub path: String,
    pub args: String,
    pub cwd: String,
    pub members: Vec<String>,
    pub x: f32,
    pub y: f32,
}
impl Star {
    pub fn new(kind: Kind, x: f32, y: f32) -> Self {
        Self {
            kind,
            name: String::new(),
            path: String::new(),
            args: String::new(),
            cwd: String::new(),
            members: vec![],
            x,
            y,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Sky {
    pub stars: Vec<Star>,
    pub links: Vec<(usize, usize)>,
    pub lines: bool,
    pub pulse: bool,
    pub twinkle: bool,
    pub left: bool,
    pub wallpaper: usize,
    pub intensity: f32,
    pub speed: f32,
    pub opacity: f32,
    pub width: f32,
    pub height: f32,
    pub size: f32,
}
impl Default for Sky {
    fn default() -> Self {
        Self {
            stars: vec![],
            links: vec![],
            lines: true,
            pulse: false,
            twinkle: false,
            left: false,
            wallpaper: 1,
            intensity: 0.22,
            speed: 1.,
            opacity: 0.88,
            width: 420.,
            height: 320.,
            size: 1.,
        }
    }
}
impl Sky {
    pub fn connect(&mut self, a: usize, b: usize) {
        if a == b || a.max(b) >= self.stars.len() {
            return;
        }
        let edge = (a.min(b), a.max(b));
        if self.links.contains(&edge) {
            self.links.retain(|e| *e != edge)
        } else {
            self.links.push(edge);
            self.lines = true
        }
    }
    pub fn remove(&mut self, i: usize) {
        self.stars.remove(i);
        self.links.retain(|&(a, b)| a != i && b != i);
        for (a, b) in &mut self.links {
            if *a > i {
                *a -= 1
            }
            if *b > i {
                *b -= 1
            }
        }
    }
}
// All dimensions are logical points, relative to the usable monitor area.
pub fn place(x: f32, y: f32, w: f32, h: f32, sw: f32, sh: f32, left: bool) -> (f32, f32) {
    let l = x - w - 18.;
    let r = x + 18.;
    let prefer = if left { l } else { r };
    let px = if prefer < 8. || prefer + w > sw - 8. {
        if x < sw * 0.5 {
            r
        } else {
            l
        }
    } else {
        prefer
    };
    (
        px.clamp(8., (sw - w - 8.).max(8.)),
        (y - h * 0.5).clamp(8., (sh - h - 8.).max(8.)),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn side() {
        assert_eq!(
            place(500., 300., 200., 200., 1000., 600., false),
            (518., 200.)
        );
        assert_eq!(
            place(500., 300., 200., 200., 1000., 600., true),
            (282., 200.)
        );
    }
    #[test]
    fn edges() {
        assert_eq!(
            place(990., 590., 200., 200., 1000., 600., false),
            (772., 392.)
        );
        assert_eq!(place(5., 1., 200., 200., 1000., 600., true), (23., 8.));
    }
    #[test]
    fn graph() {
        let mut s = Sky::default();
        s.stars = vec![Star::new(Kind::File, 0., 0.); 4];
        s.connect(1, 1);
        s.connect(1, 3);
        s.connect(0, 2);
        s.remove(1);
        assert_eq!(s.links, vec![(0, 1)]);
        s.connect(1, 0);
        assert!(s.links.is_empty());
    }
    #[test]
    fn roundtrip() {
        let mut s = Sky::default();
        let mut a = Star::new(Kind::Container, 0.1, 0.3);
        a.members.push("D:/星".into());
        s.stars.push(a);
        let r: Sky = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(r.stars[0].members, ["D:/星"]);
    }
}
