//! The UI sees a per-output desktop. Only the niri adapter knows event schemas,
//! socket framing or the difference between active and focused workspaces.
mod niri;
pub use niri::Niri;
use std::{collections::HashMap, io};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: u64,
    pub name: String,
    pub active: bool,
    pub urgent: bool,
    pub can_activate: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Desktop {
    pub workspaces: Vec<Workspace>,
    pub title: Option<String>,
}

pub trait Compositor {
    fn desktop(&self, output: &str) -> Desktop;
    fn focused_output(&self) -> Option<&str>;
    fn focus(&mut self, output: &str, id: u64) -> io::Result<()>;
}

#[derive(Default)]
pub struct MockDesktop {
    active: HashMap<String, u64>,
}

impl Compositor for MockDesktop {
    fn desktop(&self, output: &str) -> Desktop {
        let active = self.active.get(output).copied().unwrap_or(1);
        Desktop {
            workspaces: (1..=2)
                .map(|id| Workspace {
                    id,
                    name: id.to_string(),
                    active: active == id,
                    urgent: false,
                    can_activate: true,
                })
                .collect(),
            title: Some(if active == 1 { "Desktop" } else { "Alacritty" }.into()),
        }
    }
    fn focused_output(&self) -> Option<&str> {
        None
    }
    fn focus(&mut self, output: &str, id: u64) -> io::Result<()> {
        if (1..=2).contains(&id) {
            self.active.insert(output.into(), id);
        }
        Ok(())
    }
}
