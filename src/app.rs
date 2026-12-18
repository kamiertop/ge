use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::DefaultTerminal;
use tui_textarea::{CursorMove, Input, TextArea};

use crate::{
    emoji::{Emoji, PrefixFormat, filter_emojis, git_emojis},
    git::GitStatus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Browse,
    Search,
    Message,
    Confirm,
}

// The main application state and logic.
pub struct App {
    emojis: Vec<Emoji>,
    filtered: Vec<usize>,
    selected: usize,
    picked: Option<usize>,
    prefix_format: PrefixFormat,
    git_status: GitStatus,
    search_textarea: TextArea<'static>,
    message_textarea: TextArea<'static>,
    submitted_message: Option<String>,
    mode: Mode,
    should_quit: bool,
    message: String,
}

impl App {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self::with_options(
            PrefixFormat::default(),
            GitStatus::Ready { staged_files: 1 },
        )
    }

    pub fn with_options(prefix_format: PrefixFormat, git_status: GitStatus) -> Self {
        let emojis = git_emojis();
        let filtered = (0..emojis.len()).collect();

        Self {
            emojis,
            filtered,
            selected: 0,
            picked: None,
            prefix_format,
            git_status,
            search_textarea: TextArea::default(),
            message_textarea: TextArea::default(),
            submitted_message: None,
            mode: Mode::Browse,
            should_quit: false,
            message: "Use ↑/↓ to move, / to search, Tab to toggle format, Enter to select".into(),
        }
    }

    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        while !self.should_quit {
            terminal.draw(|frame| crate::ui::render(frame, self))?;
            self.handle_event()?;
        }

        Ok(())
    }

    // Getters for the UI to access the app state.
    pub fn emojis(&self) -> &[Emoji] {
        &self.emojis
    }

    pub fn filtered(&self) -> &[usize] {
        &self.filtered
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn selected_emoji(&self) -> Option<&Emoji> {
        self.filtered
            .get(self.selected)
            .and_then(|index| self.emojis.get(*index))
    }

    pub fn picked_emoji(&self) -> Option<&Emoji> {
        self.picked.and_then(|index| self.emojis.get(index))
    }

    pub fn prefix_format(&self) -> PrefixFormat {
        self.prefix_format
    }

    pub fn git_status(&self) -> &GitStatus {
        &self.git_status
    }

    pub fn query(&self) -> &str {
        &self.search_textarea.lines()[0]
    }

    pub fn commit_text(&self) -> &str {
        &self.message_textarea.lines()[0]
    }

    pub fn submitted_message(&self) -> Option<&str> {
        self.submitted_message.as_deref()
    }

    pub fn pending_message(&self) -> Option<String> {
        let emoji = self.picked_emoji()?;
        emoji.format_commit(self.prefix_format, self.commit_text())
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn query_cursor(&self) -> usize {
        let char_idx = self.search_textarea.cursor().1;
        char_to_byte(self.query(), char_idx)
    }

    pub fn commit_cursor(&self) -> usize {
        let char_idx = self.message_textarea.cursor().1;
        char_to_byte(self.commit_text(), char_idx)
    }

    fn handle_event(&mut self) -> std::io::Result<()> {
        let Event::Key(key) = event::read()? else {
            return Ok(());
        };

        if key.kind != KeyEventKind::Press {
            return Ok(());
        }

        self.handle_key_event(key);
        Ok(())
    }

    pub(crate) fn handle_key_event(&mut self, key: KeyEvent) {
        match self.mode {
            Mode::Browse => self.handle_browse_key(key),
            Mode::Search => self.handle_search_key(key),
            Mode::Message => self.handle_message_key(key),
            Mode::Confirm => self.handle_confirm_key(key),
        }
    }

    fn handle_browse_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.quit(),
            KeyCode::Char('q') => self.quit(),
            KeyCode::Esc => self.handle_browse_escape(),
            KeyCode::Tab => self.toggle_prefix_format(),
            KeyCode::Char('/') => {
                self.search_textarea.move_cursor(CursorMove::End);
                self.mode = Mode::Search;
                self.message = "Search by emoji code, description, or keyword".into();
            }
            KeyCode::Char('j') | KeyCode::Down => self.select_next(),
            KeyCode::Char('k') | KeyCode::Up => self.select_previous(),
            KeyCode::PageDown => self.select_offset(10),
            KeyCode::PageUp => self.select_offset(-10),
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.filtered.len().saturating_sub(1),
            KeyCode::Enter => self.confirm_selection(),
            _ => {}
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        // Pre-filter mode-specific keys before delegating to textarea.
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.quit();
                return;
            }
            KeyCode::Tab => {
                self.toggle_prefix_format();
                return;
            }
            KeyCode::Esc => {
                self.mode = Mode::Browse;
                self.message = "Search closed".into();
                return;
            }
            KeyCode::Enter => {
                self.confirm_selection();
                return;
            }
            KeyCode::Down => {
                self.select_next();
                return;
            }
            KeyCode::Up => {
                self.select_previous();
                return;
            }
            KeyCode::PageDown => {
                self.select_offset(10);
                return;
            }
            KeyCode::PageUp => {
                self.select_offset(-10);
                return;
            }
            _ if is_newline_key(key) => return,
            _ => {}
        }

        let prev_query = self.query().to_owned();
        self.search_textarea.input(Input::from(key));
        keep_single_line(&mut self.search_textarea);

        if self.query() != prev_query {
            self.apply_filter();
        }
    }

    fn handle_message_key(&mut self, key: KeyEvent) {
        // Pre-filter mode-specific keys.
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.quit();
                return;
            }
            KeyCode::Tab => {
                self.toggle_prefix_format();
                return;
            }
            KeyCode::Esc => {
                self.mode = Mode::Browse;
                self.picked = None;
                self.message = if self.query().is_empty() {
                    "Selection canceled. Pick another emoji.".into()
                } else {
                    "Selection canceled. Pick another emoji or press Esc to clear search.".into()
                };
                return;
            }
            KeyCode::Enter => {
                self.review_message();
                return;
            }
            _ if is_newline_key(key) => return,
            _ => {}
        }

        self.message_textarea.input(Input::from(key));
        keep_single_line(&mut self.message_textarea);
    }

    fn handle_confirm_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.quit(),
            KeyCode::Tab => self.toggle_prefix_format(),
            KeyCode::Esc => {
                self.mode = Mode::Message;
                self.message = "Edit commit message, or press Esc to re-select emoji.".into();
            }
            KeyCode::Enter => self.submit_message(),
            _ => {}
        }
    }

    fn handle_browse_escape(&mut self) {
        if !self.query().is_empty() {
            self.search_textarea = TextArea::default();
            self.filtered = (0..self.emojis.len()).collect();
            self.selected = 0;
            self.message = "Search cleared".into();
        } else {
            self.message = "Press q or Ctrl-C to quit".into();
        }
    }

    fn toggle_prefix_format(&mut self) {
        self.prefix_format = self.prefix_format.toggle();
        self.message = format!("Commit prefix format: {}", self.prefix_format.label());
    }

    fn apply_filter(&mut self) {
        self.filtered = filter_emojis(&self.emojis, self.query());
        self.selected = 0;
        self.message = match self.filtered.len() {
            0 => "No matching git emoji".into(),
            1 => "1 match".into(),
            count => format!("{count} matches"),
        };
    }

    fn select_next(&mut self) {
        if self.filtered.is_empty() {
            return;
        }

        self.selected = (self.selected + 1).min(self.filtered.len() - 1);
    }

    fn select_previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    fn select_offset(&mut self, offset: isize) {
        if self.filtered.is_empty() {
            return;
        }

        self.selected = self
            .selected
            .saturating_add_signed(offset)
            .min(self.filtered.len() - 1);
    }

    fn confirm_selection(&mut self) {
        if let Some(index) = self.filtered.get(self.selected).copied() {
            let emoji = &self.emojis[index];
            self.picked = Some(index);
            // Reset message textarea to a single empty line.
            self.message_textarea = TextArea::default();
            self.mode = Mode::Message;
            self.message = format!(
                "Selected {} {}. Type commit message, or press Esc to re-select.",
                emoji.icon,
                emoji.prefix(self.prefix_format)
            );
        }
    }

    fn review_message(&mut self) {
        let text = self.commit_text().trim();

        if text.is_empty() {
            self.message = "Commit message cannot be empty".into();
            return;
        }

        if self.picked_emoji().is_some() {
            self.mode = Mode::Confirm;
            self.message = "Review commit message. Enter to commit, Esc to edit.".into();
        }
    }

    fn submit_message(&mut self) {
        if let Some(message) = self.pending_message() {
            self.submitted_message = Some(message);
            self.should_quit = true;
        }
    }

    fn quit(&mut self) {
        self.should_quit = true;
    }
}

fn is_newline_key(key: KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char('j' | 'm')) && key.modifiers.contains(KeyModifiers::CONTROL)
}

fn keep_single_line(textarea: &mut TextArea<'static>) {
    if textarea.lines().len() > 1 {
        let merged = textarea.lines().join(" ");
        *textarea = TextArea::from([merged]);
        textarea.move_cursor(CursorMove::End);
    }
}

/// Convert a 0-based character index to a byte index in `text`.
/// `tui-textarea` tracks cursor position as character offset, not byte
/// offset, so we must convert before using it with `str::split_at`.
fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl_key(ch: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL)
    }

    fn type_text(app: &mut App, text: &str) {
        for ch in text.chars() {
            app.handle_key_event(key(KeyCode::Char(ch)));
        }
    }

    #[test]
    fn filters_selects_confirms_and_submits_commit_message() {
        let mut app = App::new();

        // Enter search mode and search for "sparkles"
        app.handle_key_event(key(KeyCode::Char('/')));
        assert_eq!(app.mode(), Mode::Search);
        type_text(&mut app, "sparkles");
        assert_eq!(app.selected_emoji().unwrap().code, ":sparkles:");

        // Confirm emoji selection -> Message mode
        app.handle_key_event(key(KeyCode::Enter));
        assert_eq!(app.mode(), Mode::Message);
        assert_eq!(app.picked_emoji().unwrap().code, ":sparkles:");

        // Empty message should not proceed to Confirm mode
        app.handle_key_event(key(KeyCode::Enter));
        assert_eq!(app.mode(), Mode::Message);
        assert!(app.message().contains("empty"));

        // Type commit message -> Confirm mode
        type_text(&mut app, "add dark mode");
        app.handle_key_event(key(KeyCode::Enter));
        assert_eq!(app.mode(), Mode::Confirm);
        assert_eq!(
            app.pending_message().as_deref(),
            Some(":sparkles: add dark mode")
        );

        // Toggle prefix format in Confirm mode -> Icon format
        app.handle_key_event(key(KeyCode::Tab));
        assert_eq!(app.prefix_format(), PrefixFormat::Icon);
        assert_eq!(app.pending_message().as_deref(), Some("✨ add dark mode"));

        // Confirm submission
        app.handle_key_event(key(KeyCode::Enter));
        assert_eq!(app.submitted_message(), Some("✨ add dark mode"));
        assert!(app.should_quit);
    }

    #[test]
    fn escape_navigates_back_through_modes() {
        let mut app = App::new();

        // Browse -> Search -> Esc -> Browse
        app.handle_key_event(key(KeyCode::Char('/')));
        assert_eq!(app.mode(), Mode::Search);
        app.handle_key_event(key(KeyCode::Esc));
        assert_eq!(app.mode(), Mode::Browse);

        // Browse -> Message -> Confirm -> Esc -> Message -> Esc -> Browse
        app.handle_key_event(key(KeyCode::Enter));
        assert_eq!(app.mode(), Mode::Message);
        type_text(&mut app, "format code");
        app.handle_key_event(key(KeyCode::Enter));
        assert_eq!(app.mode(), Mode::Confirm);

        app.handle_key_event(key(KeyCode::Esc));
        assert_eq!(app.mode(), Mode::Message);
        assert_eq!(app.commit_text(), "format code");

        app.handle_key_event(key(KeyCode::Esc));
        assert_eq!(app.mode(), Mode::Browse);
        assert!(app.picked_emoji().is_none());
        assert!(!app.should_quit);

        // Pressing Esc again in Browse never quits; it clears active search first.
        app.handle_key_event(key(KeyCode::Char('/')));
        type_text(&mut app, "bug");
        assert!(app.filtered().len() < app.emojis().len());
        app.handle_key_event(key(KeyCode::Enter)); // Message mode
        app.handle_key_event(key(KeyCode::Esc)); // Back to Browse (re-select)
        assert_eq!(app.mode(), Mode::Browse);
        assert!(app.picked_emoji().is_none());
        assert!(!app.should_quit);

        app.handle_key_event(key(KeyCode::Esc)); // Clear search filter
        assert_eq!(app.query(), "");
        assert_eq!(app.filtered().len(), app.emojis().len());
        assert!(!app.should_quit);

        app.handle_key_event(key(KeyCode::Esc)); // Still does not quit
        assert!(!app.should_quit);

        app.handle_key_event(key(KeyCode::Char('q'))); // Explicit quit
        assert!(app.should_quit);
    }

    #[test]
    fn ignores_newline_shortcuts_and_handles_multibyte_cursor() {
        let mut app = App::new();
        app.handle_key_event(key(KeyCode::Enter)); // Message mode

        type_text(&mut app, "新增功能");
        app.handle_key_event(ctrl_key('j'));
        app.handle_key_event(ctrl_key('m'));

        assert_eq!(app.commit_text(), "新增功能");
        assert_eq!(app.commit_cursor(), "新增功能".len());

        app.handle_key_event(key(KeyCode::Left));
        assert_eq!(app.commit_cursor(), "新增功".len());
    }
}
