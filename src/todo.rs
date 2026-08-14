use serde::{Deserialize, Serialize};

const MAX_TODOS: usize = 100;
const MAX_TEXT_LENGTH: usize = 80;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodoItem {
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Default)]
pub struct TodoList {
    items: Vec<TodoItem>,
    selected: usize,
    input: Option<String>,
}

impl TodoList {
    pub fn from_items(items: Vec<TodoItem>) -> Result<Self, String> {
        validate_items(&items)?;
        Ok(Self {
            items,
            selected: 0,
            input: None,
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

    pub fn complete_preview(&mut self) -> bool {
        let Some(index) = self.items.iter().position(|item| !item.done) else {
            return false;
        };
        self.items[index].done = true;
        self.selected = index;
        true
    }

    pub const fn selected(&self) -> usize {
        self.selected
    }

    pub fn input(&self) -> Option<&str> {
        self.input.as_deref()
    }

    pub const fn is_editing(&self) -> bool {
        self.input.is_some()
    }

    pub fn begin_add(&mut self) {
        if self.items.len() < MAX_TODOS {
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
        });
        self.selected = self.items.len() - 1;
        true
    }

    pub fn move_selection(&mut self, direction: i8) {
        if self.items.is_empty() {
            self.selected = 0;
            return;
        }
        self.selected = (self.selected as i64 + i64::from(direction))
            .rem_euclid(self.items.len() as i64) as usize;
    }

    pub fn toggle_selected(&mut self) -> bool {
        let Some(item) = self.items.get_mut(self.selected) else {
            return false;
        };
        item.done = !item.done;
        true
    }

    pub fn delete_selected(&mut self) -> bool {
        if self.items.get(self.selected).is_none() {
            return false;
        }
        self.items.remove(self.selected);
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        true
    }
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
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_toggles_and_deletes_a_task() {
        let mut todos = TodoList::default();
        todos.begin_add();
        for character in "  ship coclock  ".chars() {
            todos.push_char(character);
        }
        assert!(todos.submit_add());
        assert_eq!(todos.items()[0].text, "ship coclock");
        assert!(todos.toggle_selected());
        assert!(todos.items()[0].done);
        assert!(todos.delete_selected());
        assert!(todos.items().is_empty());
    }

    #[test]
    fn selection_wraps_in_both_directions() {
        let mut todos = TodoList::from_items(vec![
            TodoItem {
                text: "one".into(),
                done: false,
            },
            TodoItem {
                text: "two".into(),
                done: false,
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
            },
            TodoItem {
                text: "next task".into(),
                done: false,
            },
        ])
        .unwrap();
        assert_eq!(todos.preview_item().unwrap().text, "next task");
        assert_eq!(todos.remaining_count(), 1);

        let completed = TodoList::from_items(vec![TodoItem {
            text: "finished".into(),
            done: true,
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
            },
            TodoItem {
                text: "second".into(),
                done: false,
            },
        ])
        .unwrap();
        assert!(todos.complete_preview());
        assert!(todos.items()[0].done);
        assert_eq!(todos.preview_item().unwrap().text, "second");
    }
}
