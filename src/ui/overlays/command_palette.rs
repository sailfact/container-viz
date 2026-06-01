use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph},
    Frame,
};
use crate::AppState;
use super::centred_rect;

pub fn render(f: &mut Frame, area: Rect, state: &AppState) {
    let popup = centred_rect(60, 52, area);
    f.render_widget(Clear, popup);

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(" Command ");
    let inner = block.inner(popup);
    f.render_widget(block, popup);

    // Prompt row on top, results filling the rest.
    let [prompt_area, list_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner);

    let prompt = Line::from(vec![
        Span::styled(" : ", Style::default().fg(Color::Magenta)),
        Span::raw(state.command_query.as_str()),
        Span::styled("▏", Style::default().fg(Color::DarkGray)), // fake cursor
    ]);
    f.render_widget(Paragraph::new(prompt), prompt_area);

    let actions = state.palette_filtered();
    let items: Vec<ListItem> = actions
        .iter()
        .map(|a| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<12}", a.label), Style::default().add_modifier(Modifier::BOLD)),
                Span::styled(a.description.clone(), Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .highlight_style(Style::default().bg(Color::Magenta).fg(Color::Black).add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ");

    let selected = (!actions.is_empty()).then_some(state.command_selected.min(actions.len() - 1));
    let mut list_state = ListState::default().with_selected(selected);
    f.render_stateful_widget(list, list_area, &mut list_state);
}
