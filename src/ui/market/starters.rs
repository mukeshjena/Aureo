//! Starters: a new project with a good first request ready to be sent.

use dioxus::prelude::*;

use crate::state::session::{drafts, Nav, Page};
use crate::state::Ctx;
use crate::storage::repos::code;
use crate::ui::code::projects::create::{create, home};

pub struct Starter {
    pub name: &'static str,
    pub about: &'static str,
    /// The request that waits in the message box.
    ask: &'static str,
}

const fn starter(name: &'static str, about: &'static str, ask: &'static str) -> Starter {
    Starter { name, about, ask }
}

pub const ALL: [Starter; 20] = [
    starter("Android app", "Kotlin, built into an APK", "Build an Android app in Kotlin with Jetpack Compose for [what it does, and for whom]. A look of its own in light and dark, data kept on the phone, tests, and the finished APK to install."),
    starter("Flutter app", "Android, iPhone and web", "Build a Flutter app for [what it does]. Clean structure, light and dark, tests, and start its web preview. Add a GitHub workflow that builds the APK."),
    starter(".NET app", "C#, ASP.NET Core and Blazor", "Build a web app with .NET 10 and Blazor for [what it manages]: EF Core with SQLite, sign-in, lists with search and paging, forms with checks, and tests. Start it."),
    starter("How does it work?", "Look inside an app with REA", "Use REA to find out how [feature] works in [the file or folder you have, which you own or may examine]. Explain it with the evidence, then build a version of my own of it."),
    starter("Landing page", "One page that presents a product", "Build a landing page for [what it is, and for whom]. Plain HTML, CSS and JavaScript, with a clear first screen, how it works, benefits, prices and questions."),
    starter("Portfolio", "Show who you are and what you made", "Build a personal portfolio for [your name and what you do]: a short introduction, selected work with a page for each project, about me, and how to reach me. Light and dark."),
    starter("Online shop", "Products, cart and checkout", "Build a small online shop that sells [products]: a list with search and filters, product pages, a cart that is kept between visits, and a checkout form. Use sample products."),
    starter("Dashboard", "Numbers, charts and tables", "Build a dashboard for [what is measured] with key numbers, a line and a bar chart drawn with SVG, a table that can be sorted and searched, and a choice of time span. Use realistic sample data."),
    starter("Notes app", "Write, tag and find notes", "Build a notes app that runs in the browser: create, edit, pin, tag, search and delete notes with Markdown, saved on the device, with export and import as a file."),
    starter("Habit tracker", "Days, streaks and progress", "Build a habit tracker for phones: add habits with a goal per week, tick off days, show streaks and a month view, and keep everything on the device."),
    starter("Money tracker", "Spending by month and category", "Build a money tracker: quick entry of spending and income, categories, budgets per month, a chart by category, and export as CSV. Keep the data on the device."),
    starter("Puzzle game", "A small game for phone and computer", "Build a puzzle game like 2048 with touch and keyboard control, smooth movement, undo, best score, sound with a mute button, and a clear end screen."),
    starter("Arcade game", "Fast, with levels and high score", "Build an arcade game in a canvas: [idea, for example a space shooter]. Touch and keyboard, rising difficulty, particles, sound, pause and a high score."),
    starter("Quiz", "Questions, timer and result", "Build a quiz about [subject]: 15 good questions of rising difficulty, a timer, feedback after each answer with a short explanation, and a result to share."),
    starter("React app", "Vite, TypeScript and routes", "Create a React app with Vite and TypeScript for [purpose]. Set up routing, a clean folder structure, a small set of shared components and tests, then start it."),
    starter("Next.js site", "Server-rendered pages", "Create a Next.js site with TypeScript and the app router for [purpose], with a home page, a blog read from Markdown files, good metadata, and start it."),
    starter("API with Node", "Express, checks and tests", "Create a web API with Node.js and Express for [things it manages]: routes to list, read, create, change and delete, checked input, clear errors, SQLite storage and tests. Start it and show how to call it."),
    starter("API with Python", "FastAPI with its own docs page", "Create a web API with Python and FastAPI for [things it manages]: typed models, SQLite storage, clear errors and tests. Start it and open its docs page."),
    starter("Command-line tool", "A program for the terminal", "Create a command-line tool in Python that [what it does]. Good help text, clear errors, tests and a README with examples."),
    starter("Data report", "From a file to charts and answers", "Analyse the data in [file or subject] with Python: clean it, answer [question], and make a readable HTML report with charts and the main findings first."),
];

/// Makes the project and opens it with the request waiting.
pub fn begin(ctx: &Ctx, mut page: Nav, s: &Starter) -> Result<(), String> {
    let taken: Vec<String> = code::list(&ctx.db, &ctx.owner_id)
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.name)
        .collect();
    let name = (1..)
        .map(|n| match n {
            1 => s.name.to_string(),
            n => format!("{} {n}", s.name),
        })
        .find(|n| !taken.contains(n))
        .unwrap_or_default();
    let id = create(ctx, &home(ctx).to_string_lossy(), &name, true)?;
    drafts::set(&id, s.ask);
    page.project.set(Some(id));
    page.set(Page::Code);
    Ok(())
}
