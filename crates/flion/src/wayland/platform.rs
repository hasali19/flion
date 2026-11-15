use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::engine::FlutterPlatform;

pub struct WaylandPlatform {
    pressed_keys: Rc<RefCell<BTreeMap<u64, u64>>>,
}

impl WaylandPlatform {
    pub fn new(pressed_keys: Rc<RefCell<BTreeMap<u64, u64>>>) -> WaylandPlatform {
        WaylandPlatform { pressed_keys }
    }
}

impl FlutterPlatform for WaylandPlatform {
    fn get_keyboard_state(&self) -> BTreeMap<u64, u64> {
        self.pressed_keys.borrow().clone()
    }
}
