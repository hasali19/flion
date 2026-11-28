pub mod codec;
pub mod compositor;
pub mod egl;
pub mod engine;
pub mod standard_method_channel;
pub mod task_queue;
pub mod text_input;
pub mod wayland;

use std::marker::PhantomData;

pub struct FlionAppBuilder<'a> {
    _p: PhantomData<&'a ()>,
}

impl<'a> FlionAppBuilder<'a> {
    pub fn build(self) -> eyre::Result<FlionApp> {
        Ok(FlionApp)
    }
}

pub struct FlionApp;

impl FlionApp {
    pub fn builder<'a>() -> FlionAppBuilder<'a> {
        FlionAppBuilder { _p: PhantomData }
    }

    pub fn run_event_loop(self) -> eyre::Result<()> {
        wayland::run_app()
    }
}
