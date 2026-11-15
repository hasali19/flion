use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::engine::{FlutterPlatform, SystemMouseCursor};
use crate::wayland::mouse_cursor::MouseCursor;

pub struct WaylandPlatform {
    pressed_keys: Rc<RefCell<BTreeMap<u64, u64>>>,
    mouse_cursor: Rc<RefCell<MouseCursor>>,
}

impl WaylandPlatform {
    pub fn new(
        pressed_keys: Rc<RefCell<BTreeMap<u64, u64>>>,
        mouse_cursor: Rc<RefCell<MouseCursor>>,
    ) -> WaylandPlatform {
        WaylandPlatform {
            pressed_keys,
            mouse_cursor,
        }
    }
}

impl FlutterPlatform for WaylandPlatform {
    fn get_keyboard_state(&self) -> BTreeMap<u64, u64> {
        self.pressed_keys.borrow().clone()
    }

    fn activate_system_cursor(&self, cursor: SystemMouseCursor) {
        self.mouse_cursor.borrow_mut().set_system_cursor(cursor);
    }
}
