//! The skills that come with the app.

use super::Skill;

macro_rules! skill {
    ($id:literal, $name:literal, $about:literal) => {
        Skill {
            id: $id,
            name: $name,
            about: $about,
            text: include_str!(concat!("../../../../assets/skills/", $id, ".md")),
        }
    };
}

pub const ALL: [Skill; 54] = [
    skill!(
        "stack",
        "What to build with",
        "Picks the language and framework that fit the work"
    ),
    skill!(
        "android",
        "Android app",
        "Kotlin and Compose, built here into an APK"
    ),
    skill!(
        "flutter",
        "Flutter",
        "One app for Android, iPhone and the web"
    ),
    skill!(
        "react-native",
        "React Native",
        "Mobile apps with Expo for people who know React"
    ),
    skill!(
        "dotnet",
        "C# and .NET",
        "ASP.NET Core, Blazor, services and tools"
    ),
    skill!(
        "frameworks",
        "Web frameworks",
        "Next.js, Vue, Svelte, Angular and Astro"
    ),
    skill!(
        "desktop",
        "Desktop programs",
        "Tauri, Electron and Avalonia for PC and Mac"
    ),
    skill!(
        "reverse-engineering",
        "Reverse engineering (REA)",
        "Shows how an app or program works inside, to rebuild it"
    ),
    skill!(
        "clone-site",
        "Clone a website",
        "Rebuilds an existing site from measurements, part by part"
    ),
    skill!(
        "web-design",
        "Web design",
        "Pages with a look of their own, light and dark"
    ),
    skill!(
        "landing-page",
        "Landing page",
        "Structure and words that make people act"
    ),
    skill!(
        "react",
        "React",
        "Components, state, effects and forms done well"
    ),
    skill!(
        "api",
        "Web API",
        "Routes, errors, checks and sign-in for a backend"
    ),
    skill!(
        "database",
        "Database",
        "Tables, indexes, queries and migrations"
    ),
    skill!(
        "testing",
        "Testing",
        "Tests that find mistakes and survive changes"
    ),
    skill!(
        "debugging",
        "Debugging",
        "From an error to its real cause, step by step"
    ),
    skill!(
        "security",
        "Security review",
        "Finds weak spots that can really be abused"
    ),
    skill!(
        "performance",
        "Performance",
        "Measures first, then makes it fast"
    ),
    skill!(
        "accessibility",
        "Accessibility",
        "Works with keyboard, screen reader and zoom"
    ),
    skill!("seo", "Search engines", "Pages that can be found"),
    skill!("refactor", "Refactoring", "Simpler code that does the same"),
    skill!(
        "documentation",
        "Documentation",
        "READMEs and guides people can follow"
    ),
    skill!(
        "data-analysis",
        "Data analysis",
        "Clean numbers, honest charts, clear answers"
    ),
    skill!("game", "Games", "Game loops, controls and the right feel"),
    skill!(
        "mobile-ui",
        "Phone screens",
        "Layouts for thumbs and small screens"
    ),
    skill!(
        "pwa",
        "Installable web app",
        "Works offline and from the home screen"
    ),
    skill!(
        "commits",
        "Commits and pull requests",
        "A history others can read"
    ),
    skill!(
        "python",
        "Python",
        "Clean modules, types, tests and packages"
    ),
    skill!(
        "ai-apps",
        "Apps with AI",
        "Prompts, streaming, tools and limits"
    ),
    skill!(
        "web-app",
        "Apps and dashboards",
        "Screens for daily work with all their states"
    ),
    skill!(
        "shop",
        "Online shop",
        "From the list of products to the checkout"
    ),
    skill!("motion", "Motion", "Animations that explain and feel right"),
    skill!(
        "brand",
        "Colours, type and logo",
        "A look that belongs to one subject"
    ),
    skill!(
        "ui-review",
        "Design check",
        "Finds and fixes what looks or works badly"
    ),
    skill!(
        "documents",
        "Documents and PDF",
        "Reports, books, invoices and letters"
    ),
    skill!(
        "resume",
        "CV and resume",
        "Set with LaTeX, as PDF and source"
    ),
    skill!("word", "Word documents", "Reports, proposals and contracts"),
    skill!("research", "Research", "Facts from good sources, checked"),
    skill!("slides", "Slides", "Presentations that tell a story"),
    skill!(
        "spreadsheet",
        "Spreadsheets",
        "Real formulas, clear formats, honest charts"
    ),
    skill!(
        "poster",
        "Posters and pictures",
        "Posts, banners and cards with one strong idea"
    ),
    skill!(
        "restaurant",
        "Restaurants and local places",
        "Menu, hours, tables and the way there"
    ),
    skill!("portfolio", "Portfolio", "Work shown so that people write"),
    skill!(
        "saas",
        "Software product site",
        "The product itself as the picture, with plans and docs"
    ),
    skill!("booking", "Booking", "Days, free times and a clear summary"),
    skill!(
        "content-site",
        "Blog and documentation",
        "Pages made for reading and finding"
    ),
    skill!(
        "large-app",
        "Large sites and apps",
        "A plan, slices that work, and helpers side by side"
    ),
    skill!(
        "sign-in",
        "Accounts and forms",
        "Sign-in, safe sessions and forms people finish"
    ),
    skill!(
        "full-stack",
        "App with a server",
        "Pages, routes and data that start with one command"
    ),
    skill!(
        "chat-social",
        "Chat and social",
        "Talks, feeds and profiles that feel right"
    ),
    skill!(
        "learning",
        "Learning tools",
        "Courses, quizzes and cards to remember"
    ),
    skill!(
        "event",
        "Events",
        "Programme, tickets and answers from guests"
    ),
    skill!(
        "design-kit",
        "Design kit",
        "Changes the look of a page that uses the kit"
    ),
    skill!("copywriting", "Copywriting", "Words people read to the end"),
];
