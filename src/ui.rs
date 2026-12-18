use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
};

use crate::app::{App, Mode};

// Render the entire UI by dividing the terminal into header, body, and footer sections.
pub fn render(frame: &mut Frame<'_>, app: &App) {
    let area = frame.area();
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Min(8),
        Constraint::Length(3),
    ])
    .areas(area);

    render_header(frame, header, app);
    render_body(frame, body, app);
    render_footer(frame, footer, app);
}

// Render the header section with the title, status badges, input line, and selected emoji.
fn render_header(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let (mode_label, mode_color) = mode_badge(app.mode());
    let git_status = app.git_status();
    let git_style = if git_status.is_ready() {
        Style::new().fg(Color::Green)
    } else {
        Style::new().fg(Color::Yellow)
    };

    let title = Line::from(vec![
        Span::styled(
            "ge",
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  Git Emoji Picker  "),
        Span::styled(
            format!("[{mode_label}]"),
            Style::new().fg(mode_color).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format!("Format: {}", app.prefix_format().short_label()),
            Style::new().fg(Color::Magenta),
        ),
        Span::raw("  "),
        Span::styled(git_status.short_label(), git_style),
    ]);

    let input = match app.mode() {
        Mode::Message => {
            let text = app.commit_text();
            let cursor_pos = app.commit_cursor();
            let (before, after) = text.split_at(cursor_pos);
            Line::from(vec![
                Span::styled("Message: ", Style::new().fg(Color::DarkGray)),
                Span::raw(before),
                Span::styled(cursor(app), Style::new().fg(Color::Green)),
                Span::raw(after),
            ])
        }
        Mode::Confirm => Line::from(vec![
            Span::styled("Commit:  ", Style::new().fg(Color::DarkGray)),
            Span::styled(
                app.pending_message().unwrap_or_default(),
                Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ),
        ]),
        _ => {
            let query = app.query();
            let cursor_pos = app.query_cursor();
            let (before, after) = query.split_at(cursor_pos);
            Line::from(vec![
                Span::styled("Search:  ", Style::new().fg(Color::DarkGray)),
                Span::raw(before),
                Span::styled(cursor(app), Style::new().fg(Color::Cyan)),
                Span::raw(after),
            ])
        }
    };

    let picked = app.picked_emoji().map_or_else(
        || {
            Line::from(Span::styled(
                "Press / to search, Tab to toggle :code:/emoji prefix, Enter to pick",
                Style::new().fg(Color::DarkGray),
            ))
        },
        |emoji| {
            let esc_hint = match app.mode() {
                Mode::Message => "  (Esc to re-select)",
                Mode::Confirm => "  (Esc to edit)",
                _ => "",
            };
            Line::from(vec![
                Span::styled("Selected: ", Style::new().fg(Color::DarkGray)),
                Span::raw(format!(
                    "{} {}  ",
                    emoji.icon,
                    emoji.prefix(app.prefix_format())
                )),
                Span::raw(emoji.description_zh),
                Span::styled(esc_hint, Style::new().fg(Color::DarkGray)),
            ])
        },
    );

    let border_style = match app.mode() {
        Mode::Browse => Style::default(),
        Mode::Search => Style::new().fg(Color::Cyan),
        Mode::Message => Style::new().fg(Color::Green),
        Mode::Confirm => Style::new().fg(Color::Yellow),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style);
    frame.render_widget(
        Paragraph::new(vec![title, input, picked]).block(block),
        area,
    );
}

// Render the body section by splitting it into a list of emojis on the left and details on the right.
fn render_body(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let [list_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(area);

    render_list(frame, list_area, app);
    render_detail(frame, detail_area, app);
}

fn render_list(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let visible_rows = area.height.saturating_sub(2) as usize;
    let start = list_start(app.selected(), visible_rows, app.filtered().len());
    let end = start.saturating_add(visible_rows).min(app.filtered().len());

    let items = app.filtered()[start..end]
        .iter()
        .enumerate()
        .map(|(offset, emoji_index)| {
            let row = start + offset;
            let emoji = &app.emojis()[*emoji_index];
            let marker = if row == app.selected() { ">" } else { " " };
            let style = if row == app.selected() {
                Style::new().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default()
            };

            ListItem::new(Line::from(vec![
                Span::raw(format!("{marker} {} ", emoji.icon)),
                Span::styled(emoji.code, Style::new().add_modifier(Modifier::BOLD)),
                Span::raw(format!("  {}", emoji.description)),
            ]))
            .style(style)
        });

    let block = Block::default()
        .title(format!(
            " Emojis {}-{}/{} ",
            start.saturating_add(1).min(app.filtered().len()),
            end,
            app.filtered().len()
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded);

    frame.render_widget(List::new(items).block(block), area);
}

pub(crate) fn list_start(selected: usize, visible_rows: usize, total: usize) -> usize {
    if visible_rows == 0 || total <= visible_rows {
        return 0;
    }

    let half_page = visible_rows / 2;
    let max_start = total - visible_rows;

    selected.saturating_sub(half_page).min(max_start)
}

fn render_detail(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let lines = match app.picked_emoji().or_else(|| app.selected_emoji()) {
        Some(emoji) => vec![
            Line::from(Span::styled(
                emoji.icon,
                Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            )),
            Line::raw(""),
            Line::from(vec![
                Span::styled("Prefix: ", Color::DarkGray),
                Span::styled(
                    emoji.prefix(app.prefix_format()),
                    Style::new().fg(Color::Magenta).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled("Code:   ", Color::DarkGray),
                Span::raw(emoji.code),
            ]),
            Line::from(vec![
                Span::styled("Use:    ", Color::DarkGray),
                Span::raw(emoji.description),
            ]),
            Line::from(vec![
                Span::styled("用法:   ", Color::DarkGray),
                Span::raw(emoji.description_zh),
            ]),
            Line::raw(""),
            Line::from(Span::styled("Keywords:", Color::DarkGray)),
            Line::raw(emoji.keywords.join(", ")),
        ],
        None => vec![Line::raw("No emoji matched your search.")],
    };

    let block = Block::default()
        .title(" Detail ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded);

    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block),
        area,
    );
}

fn render_footer(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let shortcuts = match app.mode() {
        Mode::Browse if !app.query().is_empty() => {
            "↑/↓ move  / search  Esc clear  Tab format  Enter select  q quit"
        }
        Mode::Browse => "↑/↓ move  / search  Tab format  Enter select  q quit",
        Mode::Search => "type filter  ↑/↓ list  Tab format  Enter select  Esc close  Ctrl-C quit",
        Mode::Message => "type message  Tab format  Enter confirm  Esc re-select  Ctrl-C quit",
        Mode::Confirm => "Enter commit  Tab format  Esc edit  Ctrl-C quit",
    };

    let line = Line::from(vec![
        Span::styled(app.message(), Style::new().fg(Color::Green)),
        Span::raw("  "),
        Span::styled(shortcuts, Style::new().fg(Color::DarkGray)),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded);
    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn mode_badge(mode: Mode) -> (&'static str, Color) {
    match mode {
        Mode::Browse => ("Browse", Color::DarkGray),
        Mode::Search => ("Search", Color::Cyan),
        Mode::Message => ("Message", Color::Green),
        Mode::Confirm => ("Confirm", Color::Yellow),
    }
}

// Show a block cursor in the input line when in Search or Message mode.
fn cursor(app: &App) -> &'static str {
    match app.mode() {
        Mode::Browse | Mode::Confirm => "",
        Mode::Search | Mode::Message => "█",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_centered_list_scroll_window() {
        assert_eq!(list_start(0, 10, 5), 0);
        assert_eq!(list_start(0, 0, 50), 0);
        assert_eq!(list_start(3, 10, 50), 0);
        assert_eq!(list_start(15, 10, 50), 10);
        assert_eq!(list_start(49, 10, 50), 40);
    }
}
