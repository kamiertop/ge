use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::DefaultTerminal;
use tui_textarea::{CursorMove, Input, TextArea};

use crate::emoji::{Emoji, git_emojis};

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
    search_textarea: TextArea<'static>,
    message_textarea: TextArea<'static>,
    submitted_message: Option<String>,
    mode: Mode,
    should_quit: bool,
    message: String,
}

impl App {
    pub fn new() -> Self {
        let emojis = git_emojis();
        let filtered = (0..emojis.len()).collect();

        Self {
            emojis,
            filtered,
            selected: 0,
            picked: None,
            search_textarea: TextArea::default(),
            message_textarea: TextArea::default(),
            submitted_message: None,
            mode: Mode::Browse,
            should_quit: false,
            message: "Use ↑/↓ to move, / to search, Enter to select, q to quit".into(),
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
        let text = self.commit_text().trim();

        (!text.is_empty()).then(|| format!("{} {}", emoji.code, text))
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn query_cursor(&self) -> usize {
        let char_idx = self.search_textarea.cursor().1;
        char_to_byte(&self.search_textarea.lines()[0], char_idx)
    }

    pub fn commit_cursor(&self) -> usize {
        let char_idx = self.message_textarea.cursor().1;
        char_to_byte(&self.message_textarea.lines()[0], char_idx)
    }

    fn handle_event(&mut self) -> std::io::Result<()> {
        let Event::Key(key) = event::read()? else {
            return Ok(());
        };

        if key.kind != KeyEventKind::Press {
            return Ok(());
        }

        match self.mode {
            Mode::Browse => self.handle_browse_key(key),
            Mode::Search => self.handle_search_key(key),
            Mode::Message => self.handle_message_key(key),
            Mode::Confirm => self.handle_confirm_key(key),
        }

        Ok(())
    }

    fn handle_browse_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.quit(),
            KeyCode::Char('q') | KeyCode::Esc => self.quit(),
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
            _ => {}
        }

        // Delegate all other keys (text input, cursor movement, etc.) to textarea.
        let input = Input::from(key);
        self.search_textarea.input(input);
        self.apply_filter();
    }

    fn handle_message_key(&mut self, key: KeyEvent) {
        // Pre-filter mode-specific keys.
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.quit();
                return;
            }
            KeyCode::Esc => {
                self.mode = Mode::Browse;
                self.picked = None;
                self.message = "Message input canceled".into();
                return;
            }
            KeyCode::Enter => {
                self.review_message();
                return;
            }
            _ => {}
        }

        // Delegate editing keys to textarea.
        let input = Input::from(key);
        self.message_textarea.input(input);
    }

    fn handle_confirm_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.quit(),
            KeyCode::Esc => {
                self.mode = Mode::Message;
                self.message = "Edit commit message".into();
            }
            KeyCode::Enter => self.submit_message(),
            _ => {}
        }
    }

    fn apply_filter(&mut self) {
        let query = self.query().trim().to_lowercase();

        self.filtered = self
            .emojis
            .iter()
            .enumerate()
            .filter_map(|(index, emoji)| emoji.matches(&query).then_some(index))
            .collect();

        self.selected = self.selected.min(self.filtered.len().saturating_sub(1));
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
                "Selected {} {}. Type commit message.",
                emoji.icon, emoji.code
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

/// Convert a 0-based character index to a byte index in `text`.
/// `tui-textarea` tracks cursor position as character offset, not byte
/// offset, so we must convert before using it with `str::split_at`.
fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}
