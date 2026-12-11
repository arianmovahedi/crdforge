mod app;
mod editors;
mod kubectl;
mod render;

pub use app::{path_str, App, Seg};
pub use kubectl::{
    command_text, command_text_live, kinds_for, quote, warnings, FlagId, FlagValue, KubectlAction,
    KubectlStage, KubectlState, ACTIONS, JSONPATH_TEMPLATES,
};

use anyhow::Result;
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::stdout;
use std::time::Duration;

/// Runs the interactive TUI. Restores the terminal on error or exit.
pub fn run() -> Result<()> {
    finish(run_inner(None))
}

/// Runs the TUI on an existing manifest file.
pub fn run_with_file(path: &std::path::Path) -> Result<()> {
    finish(run_inner(Some(path)))
}

fn finish(result: Result<()>) -> Result<()> {
    let _ = disable_raw_mode();
    let mut out = stdout();
    let _ = execute!(out, LeaveAlternateScreen);
    result
}

fn run_inner(edit_file: Option<&std::path::Path>) -> Result<()> {
    enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(out);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut app = App::new();
    if let Some(path) = edit_file {
        if let Err(e) = app.edit_file(path) {
            // show the error in the menu footer instead of dying in raw mode
            app.say(e.to_string());
            app.screen = app::Screen::Menu;
        }
    }

    loop {
        if app.quit {
            break;
        }
        // drop footer feedback that has outlived its welcome, so the
        // key-hint line comes back on its own
        app.expire_message();
        terminal.draw(|f| render::draw(f, &mut app))?;
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                app.on_key(key);
            }
        }
        // an external command (the kubectl builder's `r`) took over the
        // terminal: force a full repaint so no shell output bleeds through
        if app.needs_clear {
            terminal.clear()?;
            app.needs_clear = false;
        }
    }

    let _ = terminal.show_cursor();
    Ok(())
}
