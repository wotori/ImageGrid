//! An editable S1 walkthrough, with the same actions for a console and a script.
use crate::demo;
use imagegrid_core::{
    commands::{Command, Operation, Session},
    model::{CommandId, ItemId, SelectionId},
    navigation::{Navigator, Step},
    selection::Selection,
};
use std::ffi::OsString;
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;
use std::sync::Arc;

const HELP: &str =
    "Actions: 01–12, next, prev, right, left, up, down, mark, undo, redo, film, teaser, quit.
next/prev follow the current ribbon. right/left follow the original interview.";

struct Review {
    session: Session,
    active: SelectionId,
    serial: u64,
}

impl Review {
    fn new() -> Self {
        let sequence = Arc::new(demo::interview());
        let selections = [demo::TEASER, demo::FILM].map(|(name, levels)| {
            let mut s = demo::layout(&sequence, name, levels);
            s.focus_on(&sequence.order()[5]).unwrap();
            s
        });
        Self {
            session: Session::new(sequence.project().clone(), 0, selections).unwrap(),
            active: SelectionId::new("teaser").unwrap(),
            serial: 0,
        }
    }

    fn current(&self) -> &Selection {
        self.session
            .selection(&self.active)
            .expect("built-in selection")
    }

    fn show(&self) {
        let s = self.current();
        let focus = s.focus().unwrap();
        println!(
            "{} · revision {} · focus {} ({})",
            self.active.as_str(),
            self.session.revision(),
            focus.as_str(),
            s.placement(focus).unwrap().as_str()
        );
        let index = s.sequence().position(focus).unwrap();
        let text = include_str!("interview.txt")
            .lines()
            .nth(index)
            .expect("S1 transcript");
        println!(
            "  {}–{} s   {text}",
            demo::TIMES[index] / 1000,
            demo::TIMES[index + 1] / 1000
        );
        for r in s.ribbons().iter().rev() {
            print!("  {:>10} ", r.name);
            for item in s.items(&r.id).unwrap() {
                let marked = s
                    .annotation(item)
                    .unwrap()
                    .is_some_and(|note| note.bookmarked);
                let label = if item == focus {
                    format!("[{}]", item.as_str())
                } else {
                    item.as_str().to_owned()
                };
                print!(" {label}{}", if marked { "*" } else { "" });
            }
            println!();
        }
    }

    fn action(&mut self, input: &str) -> Result<(), &'static str> {
        let s = self.current();
        let item = s.focus().unwrap().clone();
        let operation = match input {
            "film" | "teaser" => {
                self.active = SelectionId::new(input).unwrap();
                return Ok(());
            }
            "next" | "prev" | "right" | "left" => {
                let mut nav = Navigator::new(s, self.session.revision());
                let step = if matches!(input, "next" | "right") {
                    Step::Next
                } else {
                    Step::Previous
                };
                let target = if matches!(input, "next" | "prev") {
                    nav.step_ribbon(step);
                    nav.focus()
                } else {
                    nav.source_neighbor(step)
                }
                .cloned();
                if let Some(target) = target {
                    self.session.focus_on(&self.active, &target).unwrap();
                }
                return Ok(());
            }
            "up" | "down" => {
                let here = s.placement(&item).unwrap();
                let index = s.ribbons().iter().position(|r| &r.id == here).unwrap();
                let delta = if input == "up" { 1 } else { -1 };
                let Some(to) = index
                    .checked_add_signed(delta)
                    .and_then(|i| s.ribbons().get(i))
                else {
                    return Ok(());
                };
                Operation::Move {
                    items: vec![item],
                    target: to.id.clone(),
                }
            }
            "undo" => Operation::Undo,
            "redo" => Operation::Redo,
            "mark" => {
                let mut value = s.annotation(&item).unwrap().cloned().unwrap_or_default();
                value.bookmarked = !value.bookmarked;
                Operation::Annotate { item, value }
            }
            id if demo::IDS.contains(&id) => {
                self.session
                    .focus_on(&self.active, &ItemId::new(id).unwrap())
                    .unwrap();
                return Ok(());
            }
            _ => return Err(HELP),
        };
        let project = s.sequence().project().clone();
        self.serial += 1;
        let command = Command {
            project,
            selection: self.active.clone(),
            id: CommandId::new(&format!("review-{}", self.serial)).unwrap(),
            expected_revision: self.session.revision(),
            operation,
        };
        self.session
            .execute(command)
            .map_err(|_| "Edit rejected.")?;
        Ok(())
    }
}

pub fn run(actions: &[OsString]) -> ExitCode {
    let mut review = Review::new();
    println!("Interview · temporary session · changes stay in memory");
    review.show();
    if !actions.is_empty() {
        for token in actions {
            if token == "quit" {
                break;
            }
            if let Err(message) = review.action(token.to_str().unwrap_or_default()) {
                eprintln!("{message}");
                return ExitCode::from(2);
            }
            review.show();
        }
        return ExitCode::SUCCESS;
    }
    let interactive = io::stdin().is_terminal();
    let mut lines = io::stdin().lock().lines();
    println!("{HELP}");
    loop {
        if interactive {
            print!("> ");
            if io::stdout().flush().is_err() {
                return ExitCode::FAILURE;
            }
        }
        let Some(line) = lines.next() else { break };
        let Ok(line) = line else {
            return ExitCode::FAILURE;
        };
        for token in line.split_whitespace() {
            if token == "quit" {
                return ExitCode::SUCCESS;
            }
            if let Err(message) = review.action(token) {
                eprintln!("{message}");
                if !interactive {
                    return ExitCode::from(2);
                }
                break;
            }
            review.show();
        }
    }
    ExitCode::SUCCESS
}
