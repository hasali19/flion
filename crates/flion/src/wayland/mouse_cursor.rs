use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};

use crate::engine::SystemMouseCursor;

pub struct MouseCursor {
    pointer: Option<WlPointer>,
    shape_device: Option<WpCursorShapeDeviceV1>,
    enter_serial: Option<u32>,
    shape: Option<Shape>,
}

impl MouseCursor {
    pub fn new() -> MouseCursor {
        MouseCursor {
            pointer: None,
            shape_device: None,
            enter_serial: None,
            shape: Some(Shape::Default),
        }
    }

    pub fn set_pointer(
        &mut self,
        pointer: Option<WlPointer>,
        shape_device: Option<WpCursorShapeDeviceV1>,
    ) {
        if let Some(device) = self.shape_device.take() {
            device.destroy();
        }

        self.pointer = pointer;
        self.shape_device = shape_device;
        self.enter_serial = None;
    }

    pub fn on_enter(&mut self, serial: u32) {
        self.enter_serial = Some(serial);
        self.apply();
    }

    pub fn on_leave(&mut self) {
        self.enter_serial = None;
    }

    pub fn set_system_cursor(&mut self, cursor: SystemMouseCursor) {
        let shape = get_shape_for_flutter_cursor(cursor);
        if self.shape != shape {
            self.shape = shape;
            self.apply();
        }
    }

    fn apply(&self) {
        let Some(serial) = self.enter_serial else {
            return;
        };

        match self.shape {
            Some(shape) => {
                if let Some(device) = &self.shape_device {
                    device.set_shape(serial, shape);
                }
            }
            None => {
                if let Some(pointer) = &self.pointer {
                    pointer.set_cursor(serial, None, 0, 0);
                }
            }
        }
    }
}

impl Drop for MouseCursor {
    fn drop(&mut self) {
        if let Some(device) = self.shape_device.take() {
            device.destroy();
        }
    }
}

fn get_shape_for_flutter_cursor(cursor: SystemMouseCursor) -> Option<Shape> {
    Some(match cursor {
        SystemMouseCursor::None => return None,
        SystemMouseCursor::Basic => Shape::Default,
        SystemMouseCursor::Click => Shape::Pointer,
        SystemMouseCursor::Forbidden => Shape::NotAllowed,
        SystemMouseCursor::Wait => Shape::Wait,
        SystemMouseCursor::Progress => Shape::Progress,
        SystemMouseCursor::ContextMenu => Shape::ContextMenu,
        SystemMouseCursor::Help => Shape::Help,
        SystemMouseCursor::Text => Shape::Text,
        SystemMouseCursor::VerticalText => Shape::VerticalText,
        SystemMouseCursor::Cell => Shape::Cell,
        SystemMouseCursor::Precise => Shape::Crosshair,
        SystemMouseCursor::Move => Shape::Move,
        SystemMouseCursor::Grab => Shape::Grab,
        SystemMouseCursor::Grabbing => Shape::Grabbing,
        SystemMouseCursor::NoDrop => Shape::NoDrop,
        SystemMouseCursor::Alias => Shape::Alias,
        SystemMouseCursor::Copy => Shape::Copy,
        SystemMouseCursor::AllScroll => Shape::AllScroll,
        SystemMouseCursor::ResizeLeftRight => Shape::EwResize,
        SystemMouseCursor::ResizeUpDown => Shape::NsResize,
        SystemMouseCursor::ResizeUpLeftDownRight => Shape::NwseResize,
        SystemMouseCursor::ResizeUpRightDownLeft => Shape::NeswResize,
        SystemMouseCursor::ResizeUp => Shape::NResize,
        SystemMouseCursor::ResizeDown => Shape::SResize,
        SystemMouseCursor::ResizeLeft => Shape::WResize,
        SystemMouseCursor::ResizeRight => Shape::EResize,
        SystemMouseCursor::ResizeUpLeft => Shape::NwResize,
        SystemMouseCursor::ResizeUpRight => Shape::NeResize,
        SystemMouseCursor::ResizeDownLeft => Shape::SwResize,
        SystemMouseCursor::ResizeDownRight => Shape::SeResize,
        SystemMouseCursor::ResizeColumn => Shape::ColResize,
        SystemMouseCursor::ResizeRow => Shape::RowResize,
        SystemMouseCursor::ZoomIn => Shape::ZoomIn,
        SystemMouseCursor::ZoomOut => Shape::ZoomOut,
    })
}
