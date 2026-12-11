//! Terminal setup/teardown independent of the simulation and event loop.

use crossterm::{
    cursor::Show,
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::io;

pub(super) struct Session {
    active: bool,
}

impl Session {
    pub(super) fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        // Arm before writing setup commands; a partially written setup must also be undone.
        let session = Self { active: true };
        execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)?;
        Ok(session)
    }

    pub(super) fn finish(mut self) -> io::Result<()> {
        self.restore()
    }

    fn restore(&mut self) -> io::Result<()> {
        if !std::mem::take(&mut self.active) {
            return Ok(());
        }
        let mut out = io::stdout();
        let mouse = execute!(out, DisableMouseCapture);
        let screen = execute!(out, LeaveAlternateScreen);
        let cursor = execute!(out, Show);
        let raw = disable_raw_mode();
        // All four operations have already been attempted, including if stdout failed.
        mouse.and(screen).and(cursor).and(raw)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
