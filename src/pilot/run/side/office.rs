//! Commands that the app carries out itself: work for the agent, routines, chats and pages.

use std::sync::Arc;

use serde_json::json;

use super::super::act::Flow;
use super::super::task::Task;
use super::super::Pilot;
use super::mind::Job;
use crate::config::pilot_strings as text;
use crate::pilot::command::{label, App, Command};
use crate::pilot::desk::Project;
use crate::pilot::live::{Phase, State, Step};
use crate::pilot::tongue::strings as said;
use crate::state::now_secs;
use crate::state::session::target::{self, Target};
use crate::storage::repos::code::Place;
use crate::storage::repos::routines::{self, Routine};

/// Names listed for the model.
const LISTED: usize = 40;

/// What came of a command.
pub struct Told {
    /// For the model.
    log: String,
    /// For the person, when no model is there to say it.
    words: String,
    /// The model has to see this before it goes on.
    wait: bool,
}

pub fn told(log: impl Into<String>, words: impl Into<String>) -> Told {
    Told {
        log: log.into(),
        words: words.into(),
        wait: false,
    }
}

fn squeeze(name: &str) -> String {
    let name = name.to_lowercase();
    name.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The project that is meant: the same name, or the only one that begins with it.
fn meant<'a>(all: &'a [Project], name: &str) -> Option<&'a Project> {
    let want = squeeze(name);
    if want.is_empty() {
        return None;
    }
    all.iter().find(|p| squeeze(&p.name) == want).or_else(|| {
        let mut near = all.iter().filter(|p| squeeze(&p.name).starts_with(&want));
        near.next().filter(|_| near.next().is_none())
    })
}

impl Task {
    /// A step that was done, for the log, the history and the screen.
    pub fn done_step(&mut self, pilot: &Pilot, command: &Command, how: &str) {
        self.note(command, how);
        self.steps
            .push((crate::pilot::command::saved(command), true));
        let step = Step {
            text: label(command, None),
            ok: Some(true),
            detail: String::new(),
        };
        pilot.update(&self.run, |l| l.steps.push(step));
    }

    /// Carries out what the gate has let through.
    pub fn app(&mut self, pilot: &Arc<Pilot>, app: &App) -> Flow {
        match app {
            App::Find(what) | App::Read(what) => return self.begin_look(pilot, what),
            App::ReadScreen => return self.read_page(pilot),
            App::Inbox => return self.read_inbox(pilot),
            App::Later(_) | App::Beside(_) | App::Forward => return self.put_off(pilot, app),
            _ => {}
        }
        let command = Command::App(app.clone());
        pilot.show(&self.run, State::Acting, &label(&command, None));
        let result = match app {
            App::Projects => Ok(self.projects(pilot)),
            App::Code { project, task } => self.code(pilot, project, task),
            App::Run { line, project } => self.run_line(pilot, line, project.as_deref()),
            App::Make(what) => self.make(pilot, what),
            App::Status => Ok(self.status(pilot)),
            App::Tell(words) => self.tell(pilot, words),
            App::Halt => Ok(self.halt(pilot)),
            App::Show => self.show_work(pilot),
            App::Routines => Ok(self.routines(pilot)),
            App::Answer { n, who, text } => self.answer_note(pilot, *n, who, text),
            App::Routine { .. } => self.add_routine(pilot, app),
            App::DropRoutine(name) => self.drop_routine(pilot, name),
            App::Chat(question) => pilot.desk.chat(question).and_then(|id| {
                pilot.go(&Target::Chat(id))?;
                Ok(told("the chat is open and answers there", ""))
            }),
            App::Page(name) => target::page(name)
                .ok_or_else(|| "there is no such page".to_string())
                .and_then(|t| pilot.go(&t))
                .map(|()| told("the page is open", "")),
            _ => return Flow::Go,
        };
        match result {
            Ok(done) => {
                self.done_step(pilot, &command, &done.log);
                self.answer = Some(done.words);
                if done.wait {
                    Flow::EndReply
                } else {
                    Flow::Go
                }
            }
            Err(why) => self.refused(pilot, &command, &why),
        }
    }

    fn projects(&self, pilot: &Pilot) -> Told {
        let all = pilot.desk.projects();
        let names: Vec<&str> = all.iter().take(LISTED).map(|p| p.name.as_str()).collect();
        let list = names.join(", ");
        Told {
            wait: true,
            ..told(format!("projects, newest first: {list}"), list.clone())
        }
    }

    /// Hands a task over and keeps an eye on it from now on.
    fn hand_over(&self, pilot: &Pilot, at: Place, name: &str, words: &str, speaks: bool) -> Told {
        pilot.desk.send(&at, words);
        pilot.track(Job::new(at, name, self.tongue, speaks));
        told(
            "started, it works in the background and the person is told when it is ready: do \
not wait for it, say so in one short sentence",
            self.tongue.fill(said::STARTED, name),
        )
    }

    fn code(&self, pilot: &Pilot, name: &str, task: &str) -> Result<Told, String> {
        let project = match meant(&pilot.desk.projects(), name) {
            Some(p) => p.clone(),
            None => pilot.desk.new_project(name)?,
        };
        // Work that Pilot began there goes on in the same conversation, which knows it.
        if let Some(job) = pilot.job_in(&project.id) {
            if job.work.phase == Phase::Waits {
                return Err(self.waits(&job));
            }
            return Ok(self.hand_over(pilot, job.work.at, &project.name, task, false));
        }
        let at = pilot.desk.fresh(&project.id)?;
        Ok(self.hand_over(pilot, at, &project.name, task, false))
    }

    fn run_line(&self, pilot: &Pilot, line: &str, name: Option<&str>) -> Result<Told, String> {
        let newest = pilot.newest_job();
        let project = match name {
            Some(name) => {
                let all = pilot.desk.projects();
                let found = meant(&all, name).cloned();
                found.ok_or_else(|| format!("there is no project called {name}"))?
            }
            None => match &newest {
                Some(job) => Project {
                    id: job.work.at.project.clone(),
                    name: job.work.name.clone(),
                },
                None => pilot.desk.shelf()?,
            },
        };
        let at = match pilot.job_in(&project.id) {
            Some(job) if job.work.phase == Phase::Waits => return Err(self.waits(&job)),
            Some(job) => job.work.at,
            None => pilot.desk.fresh(&project.id)?,
        };
        // The agent runs it, so it is asked about there like every other command.
        let words = format!(
            "Run this command in the project's folder, then say in one or two short sentences \
what it showed:\n\n```\n{line}\n```"
        );
        Ok(self.hand_over(pilot, at, &project.name, &words, true))
    }

    fn make(&self, pilot: &Pilot, what: &str) -> Result<Told, String> {
        let shelf = pilot.desk.shelf()?;
        let at = pilot.desk.fresh(&shelf.id)?;
        let name = crate::domain::chat::title_from_text(what, 32);
        Ok(self.hand_over(pilot, at, &name, what, false))
    }

    /// Why nothing can be passed on now.
    fn waits(&self, job: &Job) -> String {
        format!(
            "{} waits for the person to allow or refuse something first: {}. Ask them that",
            job.work.name,
            job.question().unwrap_or_default()
        )
    }

    fn status(&mut self, pilot: &Pilot) -> Told {
        let jobs = pilot.jobs();
        if jobs.is_empty() {
            let words = self.tongue.pick(said::NO_WORK);
            return Told {
                wait: true,
                ..told(words, words)
            };
        }
        let now = now_secs();
        let running: Vec<&Job> = jobs.iter().filter(|j| j.work.ended.is_none()).collect();
        // What runs matters most; else how the newest one ended.
        let chosen = if running.is_empty() {
            jobs.iter().take(1).collect()
        } else {
            running
        };
        let words: Vec<String> = chosen.iter().map(|j| j.stands(self.tongue, now)).collect();
        // The agent's words may hold what it read somewhere.
        self.strange = true;
        let more: Vec<String> = chosen
            .iter()
            .filter(|j| !j.said.is_empty())
            .map(|j| format!("{} said: {}", j.work.name, super::look::fenced(&j.said)))
            .collect();
        let words = words.join(" ");
        Told {
            wait: true,
            ..told(format!("{words} {}", more.join(" ")), words)
        }
    }

    fn tell(&self, pilot: &Pilot, words: &str) -> Result<Told, String> {
        let job = pilot
            .newest_job()
            .ok_or_else(|| self.tongue.pick(said::NO_WORK).to_string())?;
        if job.awaits_leave() {
            return Err(self.waits(&job));
        }
        let name = job.work.name.clone();
        pilot.desk.send(&job.work.at, words);
        pilot.track(Job::new(job.work.at, &name, self.tongue, job.speaks));
        Ok(told(
            "passed on; it goes on in the background",
            self.tongue.pick(said::PASSED_ON),
        ))
    }

    fn halt(&self, pilot: &Pilot) -> Told {
        let running: Vec<Job> = pilot.jobs().into_iter().filter(Job::runs).collect();
        let Some(job) = running.first() else {
            let words = self.tongue.pick(said::NO_WORK);
            return told(words, words);
        };
        pilot.halt_job(&job.work.at);
        told(
            format!("{} is stopped", job.work.name),
            self.tongue.fill(said::ENDED, &job.work.name),
        )
    }

    fn show_work(&self, pilot: &Pilot) -> Result<Told, String> {
        let job = pilot
            .newest_job()
            .ok_or_else(|| self.tongue.pick(said::NO_WORK).to_string())?;
        pilot.open_job(&job)?;
        Ok(told("it is open", ""))
    }

    fn routines(&self, pilot: &Pilot) -> Told {
        let c = &pilot.ctx;
        let all = routines::list(&c.db, &c.owner_id).unwrap_or_default();
        let lines: Vec<String> = all
            .iter()
            .map(|r| {
                let at = match (r.at, r.cue.as_str()) {
                    (Some(at), _) => routines::clock(at),
                    (None, "") => text::BY_TAP.to_string(),
                    (None, cue) => format!("when {}", cue.split(':').next().unwrap_or(cue)),
                };
                format!("{} ({at}): {}", r.name, r.request)
            })
            .collect();
        Told {
            wait: true,
            ..told(format!("routines: {}", lines.join("; ")), lines.join("\n"))
        }
    }

    fn add_routine(&self, pilot: &Pilot, app: &App) -> Result<Told, String> {
        let App::Routine {
            name,
            at,
            cue,
            days,
            request,
        } = app
        else {
            return Err(text::NOT_SAVED.into());
        };
        let c = &pilot.ctx;
        let all = routines::list(&c.db, &c.owner_id).unwrap_or_default();
        // The same name is the same routine, with something changed.
        let old = all.iter().find(|r| squeeze(&r.name) == squeeze(name));
        let new = Routine {
            id: old.map_or_else(|| uuid::Uuid::new_v4().to_string(), |r| r.id.clone()),
            name: name.clone(),
            request: request.clone(),
            at: *at,
            cue: (*cue).to_string(),
            days: *days,
            on: true,
            created_at: old.map_or_else(now_secs, |r| r.created_at),
        };
        routines::save(&c.db, &c.owner_id, &new).map_err(|_| text::NOT_SAVED.to_string())?;
        crate::pilot::schedule(c);
        Ok(told("saved; it runs by itself then", ""))
    }

    fn drop_routine(&self, pilot: &Pilot, name: &str) -> Result<Told, String> {
        let c = &pilot.ctx;
        let all = routines::list(&c.db, &c.owner_id).unwrap_or_default();
        let found = all.iter().find(|r| squeeze(&r.name) == squeeze(name));
        let r = found.ok_or_else(|| format!("there is no routine called {name}"))?;
        routines::delete(&c.db, &c.owner_id, &r.id).map_err(|e| e.to_string())?;
        crate::pilot::schedule(c);
        Ok(told("deleted", ""))
    }
}

impl Pilot {
    /// Brings a page of Aureo to the front.
    pub(in crate::pilot) fn go(&self, target: &Target) -> Result<(), String> {
        let go = json!({ "go": target.to_string() });
        self.hands.call("app", go).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_found_by_the_way_it_is_said() {
        let p = |name: &str| Project {
            id: name.into(),
            name: name.into(),
        };
        let all = [p("To-do App"), p("Shop"), p("Shop admin"), p("Weather")];
        let name = |s: &str| meant(&all, s).map(|p| p.name.as_str());
        assert_eq!(name("todo app"), Some("To-do App"));
        assert_eq!(name("shop"), Some("Shop"));
        assert_eq!(name("weath"), Some("Weather"));
        assert_eq!(name("sho"), None, "two begin with it");
        assert_eq!(name("Notes"), None);
        assert_eq!(name("-"), None);
    }
}
