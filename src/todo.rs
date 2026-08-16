use chrono::{DateTime, FixedOffset, SecondsFormat};
use serde::{Deserialize, Serialize};

const MAX_TODOS: usize = 100;
const MAX_TEXT_LENGTH: usize = 80;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodoItem {
    pub text: String,
    pub done: bool,
    #[serde(default)]
    pub pomodoros: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
}

impl TodoItem {
    pub fn completed_at_label(&self) -> Option<String> {
        let timestamp = self.completed_at.as_deref()?;
        Some(
            DateTime::parse_from_rfc3339(timestamp)
                .map(|value| value.format("%Y-%m-%d %H:%M:%S").to_string())
                .unwrap_or_else(|_| timestamp.to_owned()),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TodoView {
    #[default]
    Active,
    Archive,
}

impl TodoView {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Archive => "ARCHIVE",
        }
    }
}

#[derive(Debug, Default)]
pub struct TodoList {
    items: Vec<TodoItem>,
    selected: usize,
    input: Option<String>,
    view: TodoView,
}

impl TodoList {
    pub fn from_items(items: Vec<TodoItem>) -> Result<Self, String> {
        validate_items(&items)?;
        let selected = items.iter().position(|item| !item.done).unwrap_or(0);
        Ok(Self {
            items,
            selected,
            input: None,
            view: TodoView::Active,
        })
    }

    pub fn items(&self) -> &[TodoItem] {
        &self.items
    }

    pub fn preview_item(&self) -> Option<&TodoItem> {
        self.items.iter().find(|item| !item.done)
    }

    pub fn remaining_count(&self) -> usize {
        self.items.iter().filter(|item| !item.done).count()
    }

    pub fn complete_preview(&mut self, completed_at: DateTime<FixedOffset>) -> bool {
        let Some(index) = self.items.iter().position(|item| !item.done) else {
            return false;
        };
        self.items[index].done = true;
        self.items[index].completed_at = Some(format_timestamp(completed_at));
        self.selected = index;
        self.normalize_selection();
        true
    }

    pub const fn selected(&self) -> usize {
        self.selected
    }

    pub const fn view(&self) -> TodoView {
        self.view
    }

    pub fn visible_items(&self) -> impl Iterator<Item = (usize, &TodoItem)> {
        let archived = self.view == TodoView::Archive;
        self.items
            .iter()
            .enumerate()
            .filter(move |(_, item)| item.done == archived)
    }

    pub fn visible_count(&self) -> usize {
        self.visible_items().count()
    }

    pub fn toggle_view(&mut self) {
        self.view = match self.view {
            TodoView::Active => TodoView::Archive,
            TodoView::Archive => TodoView::Active,
        };
        let selected = self.visible_items().next().map_or(0, |(index, _)| index);
        self.selected = selected;
    }

    pub fn input(&self) -> Option<&str> {
        self.input.as_deref()
    }

    pub const fn is_editing(&self) -> bool {
        self.input.is_some()
    }

    pub fn begin_add(&mut self) {
        if self.items.len() < MAX_TODOS {
            self.view = TodoView::Active;
            self.normalize_selection();
            self.input = Some(String::new());
        }
    }

    pub fn cancel_add(&mut self) {
        self.input = None;
    }

    pub fn push_char(&mut self, character: char) {
        let Some(input) = &mut self.input else {
            return;
        };
        if !character.is_control() && input.chars().count() < MAX_TEXT_LENGTH {
            input.push(character);
        }
    }

    pub fn pop_char(&mut self) {
        if let Some(input) = &mut self.input {
            input.pop();
        }
    }

    pub fn submit_add(&mut self) -> bool {
        let Some(input) = self.input.take() else {
            return false;
        };
        let text = input.trim();
        if text.is_empty() || self.items.len() >= MAX_TODOS {
            return false;
        }
        self.items.push(TodoItem {
            text: text.to_owned(),
            done: false,
            pomodoros: 0,
            completed_at: None,
        });
        self.view = TodoView::Active;
        self.selected = self.items.len() - 1;
        true
    }

    pub fn move_selection(&mut self, direction: i8) {
        let visible: Vec<_> = self.visible_items().map(|(index, _)| index).collect();
        if visible.is_empty() {
            self.selected = 0;
            return;
        }
        let position = visible
            .iter()
            .position(|index| *index == self.selected)
            .unwrap_or(0);
        let position =
            (position as i64 + i64::from(direction)).rem_euclid(visible.len() as i64) as usize;
        self.selected = visible[position];
    }

    pub fn toggle_selected(&mut self, completed_at: DateTime<FixedOffset>) -> bool {
        let selected = self.selected;
        let archived = self.view == TodoView::Archive;
        let Some(item) = self
            .items
            .get_mut(selected)
            .filter(|item| item.done == archived)
        else {
            return false;
        };
        item.done = !item.done;
        item.completed_at = item.done.then(|| format_timestamp(completed_at));
        self.normalize_selection();
        true
    }

    pub fn selected_item(&self) -> Option<&TodoItem> {
        let archived = self.view == TodoView::Archive;
        self.items
            .get(self.selected)
            .filter(|item| item.done == archived)
    }

    pub fn record_pomodoro(&mut self, index: usize) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        item.pomodoros = item.pomodoros.saturating_add(1);
        true
    }

    pub fn delete_selected(&mut self) -> bool {
        if self.selected_item().is_none() {
            return false;
        }
        self.items.remove(self.selected);
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.normalize_selection();
        true
    }

    fn normalize_selection(&mut self) {
        let archived = self.view == TodoView::Archive;
        if self
            .items
            .get(self.selected)
            .is_some_and(|item| item.done == archived)
        {
            return;
        }
        self.selected = self
            .items
            .iter()
            .enumerate()
            .find(|(index, item)| *index >= self.selected && item.done == archived)
            .or_else(|| {
                self.items
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, item)| item.done == archived)
            })
            .map_or(0, |(index, _)| index);
    }
}

fn format_timestamp(completed_at: DateTime<FixedOffset>) -> String {
    completed_at.to_rfc3339_opts(SecondsFormat::Secs, false)
}

pub fn validate_items(items: &[TodoItem]) -> Result<(), String> {
    if items.len() > MAX_TODOS {
        return Err(format!("'todos' supports at most {MAX_TODOS} items"));
    }
    for (index, item) in items.iter().enumerate() {
        let text = item.text.trim();
        if text.is_empty() || text.chars().count() > MAX_TEXT_LENGTH {
            return Err(format!(
                "'todos[{index}].text' must contain 1 to {MAX_TEXT_LENGTH} characters"
            ));
        }
        if text.chars().any(char::is_control) {
            return Err(format!(
                "'todos[{index}].text' cannot contain control characters"
            ));
        }
        if let Some(completed_at) = &item.completed_at
            && DateTime::parse_from_rfc3339(completed_at).is_err()
        {
            return Err(format!(
                "'todos[{index}].completed_at' must be an RFC 3339 timestamp"
            ));
        }
        if !item.done && item.completed_at.is_some() {
            return Err(format!(
                "'todos[{index}].completed_at' is only valid for completed tasks"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timestamp() -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339("2026-08-16T18:30:00+08:00").unwrap()
    }

    #[test]
    fn adds_toggles_and_deletes_a_task() {
        let mut todos = TodoList::default();
        todos.begin_add();
        for character in "  ship coclock  ".chars() {
            todos.push_char(character);
        }
        assert!(todos.submit_add());
        assert_eq!(todos.items()[0].text, "ship coclock");
        assert!(todos.toggle_selected(timestamp()));
        assert!(todos.items()[0].done);
        assert_eq!(
            todos.items()[0].completed_at.as_deref(),
            Some("2026-08-16T18:30:00+08:00")
        );
        assert_eq!(todos.visible_count(), 0);
        todos.toggle_view();
        assert_eq!(todos.view(), TodoView::Archive);
        assert_eq!(todos.visible_count(), 1);
        assert!(todos.delete_selected());
        assert!(todos.items().is_empty());
    }

    #[test]
    fn selection_wraps_in_both_directions() {
        let mut todos = TodoList::from_items(vec![
            TodoItem {
                text: "one".into(),
                done: false,
                pomodoros: 0,
                completed_at: None,
            },
            TodoItem {
                text: "two".into(),
                done: false,
                pomodoros: 0,
                completed_at: None,
            },
        ])
        .unwrap();
        todos.move_selection(-1);
        assert_eq!(todos.selected(), 1);
        todos.move_selection(1);
        assert_eq!(todos.selected(), 0);
    }

    #[test]
    fn preview_prefers_the_first_unfinished_task() {
        let todos = TodoList::from_items(vec![
            TodoItem {
                text: "finished".into(),
                done: true,
                pomodoros: 0,
                completed_at: None,
            },
            TodoItem {
                text: "next task".into(),
                done: false,
                pomodoros: 0,
                completed_at: None,
            },
        ])
        .unwrap();
        assert_eq!(todos.preview_item().unwrap().text, "next task");
        assert_eq!(todos.remaining_count(), 1);

        let completed = TodoList::from_items(vec![TodoItem {
            text: "finished".into(),
            done: true,
            pomodoros: 0,
            completed_at: None,
        }])
        .unwrap();
        assert!(completed.preview_item().is_none());
        assert_eq!(completed.remaining_count(), 0);
    }

    #[test]
    fn quick_completion_advances_to_the_next_unfinished_task() {
        let mut todos = TodoList::from_items(vec![
            TodoItem {
                text: "first".into(),
                done: false,
                pomodoros: 0,
                completed_at: None,
            },
            TodoItem {
                text: "second".into(),
                done: false,
                pomodoros: 0,
                completed_at: None,
            },
        ])
        .unwrap();
        assert!(todos.complete_preview(timestamp()));
        assert!(todos.items()[0].done);
        assert!(todos.items()[0].completed_at.is_some());
        assert_eq!(todos.preview_item().unwrap().text, "second");
        assert!(todos.record_pomodoro(1));
        assert_eq!(todos.items()[1].pomodoros, 1);
    }

    #[test]
    fn old_json_tasks_default_to_zero_pomodoros() {
        let item: TodoItem =
            serde_json::from_str(r#"{"text":"legacy task","done":false}"#).unwrap();
        assert_eq!(item.pomodoros, 0);
        assert!(item.completed_at.is_none());
    }

    #[test]
    fn archived_task_can_be_restored_and_loses_its_completion_timestamp() {
        let mut todos = TodoList::default();
        todos.begin_add();
        for character in "restore me".chars() {
            todos.push_char(character);
        }
        assert!(todos.submit_add());
        assert!(todos.toggle_selected(timestamp()));
        todos.toggle_view();
        assert_eq!(todos.selected_item().unwrap().text, "restore me");
        assert!(todos.toggle_selected(timestamp()));
        assert!(!todos.items()[0].done);
        assert!(todos.items()[0].completed_at.is_none());
        assert_eq!(todos.visible_count(), 0);
        todos.toggle_view();
        assert_eq!(todos.selected_item().unwrap().text, "restore me");
    }
}
