mod app;
mod archive_cli;
mod archive_store;
mod automata;
mod chronicle_schema;
mod cluster;
mod colony_history;
mod density;
mod ecology;
mod field;
mod life;
mod lineage;
mod memory;
mod named_archives;
mod observer;
mod particle;
mod pattern;
mod persistence;
mod render;
mod sim;
mod smarticles;
mod species;
mod terminal_session;
mod tree;
mod velocity_profile;

use anyhow::Result;
use app::App;
use crossterm::event::{self, Event, KeyCode, MouseEventKind};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{
    io,
    time::{Duration, Instant},
};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Some(launch) = archive_cli::dispatch(&args)? else {
        return Ok(());
    };
    let _ = pattern::bootstrap_pattern_layer(0);

    let session = terminal_session::Session::enter()?;
    let run = run_observatory(launch);
    let restored = session.finish();
    match (run, restored) {
        (Err(run), Err(restore)) => {
            Err(run.context(format!("terminal restoration also failed: {restore}")))
        }
        (run, restored) => run.and(restored.map_err(Into::into)),
    }
}

fn run_observatory(launch: archive_cli::Launch) -> Result<()> {
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    let mut app = match launch {
        archive_cli::Launch::Default => App::new(),
        archive_cli::Launch::Seed(seed) => App::seeded_session(seed),
        archive_cli::Launch::Named(app) => *app,
    };
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|f| render::draw(f, &app))?;

        if event::poll(Duration::from_millis(10))? {
            match event::read()? {
                Event::Key(key) => match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char(' ') => app.observer.toggle_pause(),
                    KeyCode::Char('r') => app.reset_particles(),
                    KeyCode::Char('n') => app.randomize_world(),
                    KeyCode::Char('+') | KeyCode::Char('=') => app.observer.speed_up(),
                    KeyCode::Char('-') => app.observer.slow_down(),
                    KeyCode::Left => app.observer.pan_left(),
                    KeyCode::Right => app.observer.pan_right(),
                    KeyCode::Up => app.observer.pan_up(),
                    KeyCode::Down => app.observer.pan_down(),
                    KeyCode::Char('0') => app.observer.reset_camera(),
                    _ => {}
                },
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::ScrollUp => app.observer.zoom_in(),
                    MouseEventKind::ScrollDown => app.observer.zoom_out(),
                    _ => {}
                },
                _ => {}
            }
        }

        if last_tick.elapsed() >= Duration::from_millis(app.observer.tick_ms()) {
            if !app.observer.paused() {
                app.step();
            }

            last_tick = Instant::now();
        }
    }

    app.save_on_exit()
        .map_err(|error| error.context("final Chronicle save failed"))
}
