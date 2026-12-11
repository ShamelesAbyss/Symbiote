mod app;
mod archive_cli;
mod archive_store;
mod automata;
mod cathedral_lineage;
mod chronicle_schema;
mod cluster;
mod colony_history;
mod density;
mod ecology;
mod field;
mod gaia;
mod life;
mod lineage;
mod memory;
mod morphology;
mod multiverse;
mod multiverse_cli;
mod named_archives;
mod observatory_metrics;
mod observer;
mod pacing;
mod particle;
mod pattern;
mod persistence;
mod render;
mod sim;
mod smarticles;
mod species;
mod symbiosis;
mod symbiosis_field;
mod terminal_session;
mod tree;
mod velocity_profile;

use anyhow::Result;
use app::App;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{
    io,
    time::{Duration, Instant},
};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [command, rest @ ..] = args.as_slice() {
        if command == "experiment" {
            return multiverse_cli::dispatch(rest);
        }
    }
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
    app.sample_observatory();
    let mut pace = pacing::Pacer::new(Instant::now());

    loop {
        if pace.frame_due(Instant::now()) {
            terminal.draw(|f| render::draw(f, &app))?;
            pace.rendered(Instant::now());
        }

        let interval = Duration::from_millis(app.observer.tick_ms());
        if event::poll(pace.poll_wait(Instant::now(), app.observer.paused(), interval))? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    match key.code {
                        KeyCode::Char('q') => break,
                        KeyCode::Char(' ') => {
                            app.observer.toggle_pause();
                            pace.reset_step_clock(Instant::now());
                        }
                        KeyCode::Char('m') if key.kind == KeyEventKind::Press => {
                            app.set_morphology_enabled(!app.morphology_enabled());
                            pace.invalidate();
                        }
                        KeyCode::Char('s') if key.kind == KeyEventKind::Press => {
                            app.set_symbiosis_enabled(!app.symbiosis_enabled());
                            pace.invalidate();
                        }
                        KeyCode::Char('c') if key.kind == KeyEventKind::Press => {
                            app.toggle_cathedral();
                            pace.invalidate();
                        }
                        KeyCode::Char('g') if key.kind == KeyEventKind::Press => {
                            app.set_gaia_enabled(!app.gaia_enabled());
                            pace.invalidate();
                        }
                        KeyCode::Char('G') if key.kind == KeyEventKind::Press => {
                            app.cycle_gaia_scenario();
                            pace.invalidate();
                        }
                        KeyCode::Char('b') if key.kind == KeyEventKind::Press => {
                            app.observer.toggle_braille();
                            pace.invalidate();
                        }
                        KeyCode::Char('p') if key.kind == KeyEventKind::Press => {
                            app.observer.cycle_palette();
                            pace.invalidate();
                        }
                        KeyCode::Char('h') if key.kind == KeyEventKind::Press => {
                            app.observer.toggle_high_contrast();
                            pace.invalidate();
                        }
                        KeyCode::Char('f') if key.kind == KeyEventKind::Press => {
                            app.observer.toggle_fullscreen_habitat();
                            pace.invalidate();
                        }
                        KeyCode::Char('v') if key.kind == KeyEventKind::Press => {
                            app.observer.toggle_minimap();
                            pace.invalidate();
                        }
                        KeyCode::Char('i') if key.kind == KeyEventKind::Press => {
                            app.observer.toggle_inspector();
                            pace.invalidate();
                        }
                        KeyCode::Tab => {
                            app.cycle_observed_entity(key.modifiers.contains(KeyModifiers::SHIFT));
                            pace.invalidate();
                        }
                        KeyCode::BackTab => {
                            app.cycle_observed_entity(true);
                            pace.invalidate();
                        }
                        KeyCode::Enter if key.kind == KeyEventKind::Press => {
                            app.toggle_entity_tracking();
                            pace.invalidate();
                        }
                        KeyCode::Esc => {
                            app.observer.select_entity(None);
                            pace.invalidate();
                        }
                        KeyCode::Char(']') => {
                            app.observer.zoom_in();
                            pace.invalidate();
                        }
                        KeyCode::Char('[') => {
                            app.observer.zoom_out();
                            pace.invalidate();
                        }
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
                    }
                    if matches!(
                        key.code,
                        KeyCode::Char(' ' | 'r' | 'n' | '+' | '=' | '-' | '0')
                            | KeyCode::Left
                            | KeyCode::Right
                            | KeyCode::Up
                            | KeyCode::Down
                    ) {
                        pace.invalidate();
                    }
                }
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::ScrollUp => {
                        app.observer.zoom_in();
                        pace.invalidate();
                    }
                    MouseEventKind::ScrollDown => {
                        app.observer.zoom_out();
                        pace.invalidate();
                    }
                    _ => {}
                },
                Event::Resize(_, _) => pace.invalidate(),
                _ => {}
            }
        }

        let interval = Duration::from_millis(app.observer.tick_ms());
        if pace.step_due(Instant::now(), app.observer.paused(), interval) {
            app.step();
            pace.stepped(Instant::now());
        }
    }

    app.save_on_exit()
        .map_err(|error| error.context("final Chronicle save failed"))
}
