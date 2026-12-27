use cairo::Scene;
use std::rc::Rc;

/// A page, a slide or a stretch of cells that looks the same while its key is the same, so that its pixels can be kept.
#[derive(Clone)]
pub struct Sheet {
    pub key: u64,
    pub scene: Rc<Scene>,
    /// Its box in the frame.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Units of the frame for each unit of the scene.
    pub zoom: f64,
}

#[derive(Clone)]
pub enum Item {
    Sheet(Sheet),
    /// Drawn anew each time: the caret, selections, frames.
    Scene(Scene),
}

/// All that a view shows, from the back to the front. The units are those of the window: 1/96 inch at 100 %.
#[derive(Clone, Default)]
pub struct Frame {
    pub w: f64,
    pub h: f64,
    /// Alpha, red, green, blue.
    pub back: u32,
    pub items: Vec<Item>,
}
