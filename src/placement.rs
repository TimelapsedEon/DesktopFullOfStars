// Z ranks increase from front to back. The marker is an invisible window
// left at the bottom of the application band, independent of the star layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Wait,
    Raise,
    Lower,
    Restore,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    pub host: Option<usize>,
    pub layer: Option<usize>,
    pub marker: Option<usize>,
    pub minimized: bool,
    pub topmost: bool,
    pub cloaked: bool,
}
impl Snapshot {
    pub fn raised(&self) -> bool {
        matches!((self.host,self.marker),(Some(h),Some(m)) if h<m)
    }
    pub fn correction(&self, lifted: bool) -> Step {
        if self.cloaked {
            return Step::Wait;
        }
        if self.minimized {
            return Step::Restore;
        }
        let (Some(h), Some(l), Some(_)) = (self.host, self.layer, self.marker) else {
            return if lifted { Step::Lower } else { Step::Wait };
        };
        if !self.raised() || self.topmost {
            if lifted {
                Step::Lower
            } else {
                Step::Wait
            }
        } else if h < l {
            Step::Raise
        } else {
            Step::Wait
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(h: usize, l: usize, m: usize) -> Snapshot {
        Snapshot {
            host: Some(h),
            layer: Some(l),
            marker: Some(m),
            ..Default::default()
        }
    }
    #[test]
    fn show_and_restore() {
        assert_eq!(sample(5, 3, 4).correction(false), Step::Wait);
        assert_eq!(sample(1, 3, 4).correction(false), Step::Raise);
        assert_eq!(sample(2, 1, 4).correction(true), Step::Wait);
        assert_eq!(sample(7, 1, 5).correction(true), Step::Lower);
    }
    #[test]
    fn missing_host_releases_layer() {
        assert_eq!(Snapshot::default().correction(true), Step::Lower);
        assert_eq!(Snapshot::default().correction(false), Step::Wait);
    }
    #[test]
    fn avoid_crossing_topmost_boundary() {
        let mut s = sample(1, 3, 5);
        s.topmost = true;
        assert_eq!(s.correction(false), Step::Wait);
    }
    #[test]
    fn minimized_but_not_virtual_desktop_cloaked() {
        let mut s = sample(1, 3, 5);
        s.minimized = true;
        assert_eq!(s.correction(false), Step::Restore);
        s.cloaked = true;
        assert_eq!(s.correction(true), Step::Wait);
    }
}
