//! Servers that can be added with one tap.

use super::Link;

/// GitHub's server, for which the app's sign-in is enough.
pub const GITHUB: &str = "https://api.githubcopilot.com/";

pub struct Ready {
    pub name: &'static str,
    pub about: &'static str,
    link: (&'static str, bool),
    /// Where its key comes from, when it needs one.
    pub key: Option<&'static str>,
}

impl Ready {
    pub fn link(&self) -> Link {
        match self.link {
            (url, true) => Link::Url(url.into()),
            (line, false) => Link::Command(line.into()),
        }
    }
}

const fn ready(
    name: &'static str,
    about: &'static str,
    link: &'static str,
    web: bool,
    key: Option<&'static str>,
) -> Ready {
    Ready {
        name,
        about,
        link: (link, web),
        key,
    }
}

pub const READY: [Ready; 20] = [
    ready(
        "context7",
        "Current documentation of thousands of libraries",
        "https://mcp.context7.com/mcp",
        true,
        None,
    ),
    ready(
        "deepwiki",
        "Questions about any public GitHub project",
        "https://mcp.deepwiki.com/mcp",
        true,
        None,
    ),
    ready(
        "github",
        "Issues, pull requests and code on GitHub",
        "https://api.githubcopilot.com/mcp/",
        true,
        Some("https://github.com/settings/tokens"),
    ),
    ready(
        "code-search",
        "Real examples from a million public projects",
        "https://mcp.grep.app",
        true,
        None,
    ),
    ready(
        "exa",
        "Web search made for research and code",
        "https://mcp.exa.ai/mcp",
        true,
        None,
    ),
    ready(
        "huggingface",
        "Models, data sets and papers",
        "https://huggingface.co/mcp",
        true,
        None,
    ),
    ready(
        "microsoft-learn",
        "Documentation of .NET, Azure and Windows",
        "https://learn.microsoft.com/api/mcp",
        true,
        None,
    ),
    ready(
        "aws-docs",
        "Documentation and guides of AWS",
        "https://knowledge-mcp.global.api.aws",
        true,
        None,
    ),
    ready(
        "cloudflare-docs",
        "Documentation of Cloudflare",
        "https://docs.mcp.cloudflare.com/mcp",
        true,
        None,
    ),
    ready(
        "svelte",
        "Documentation and checks for Svelte",
        "https://mcp.svelte.dev/mcp",
        true,
        None,
    ),
    ready(
        "nuxt",
        "Documentation, modules and examples of Nuxt",
        "https://nuxt.com/mcp",
        true,
        None,
    ),
    ready(
        "bun",
        "Documentation of the Bun runtime",
        "https://bun.com/docs/mcp",
        true,
        None,
    ),
    ready(
        "langchain",
        "Documentation of LangChain and LangGraph",
        "https://docs.langchain.com/mcp",
        true,
        None,
    ),
    ready(
        "supabase",
        "Your Supabase projects and databases; needs a token",
        "https://mcp.supabase.com/mcp",
        true,
        Some("https://supabase.com/dashboard/account/tokens"),
    ),
    ready(
        "neon",
        "Your Neon Postgres databases; needs a key",
        "https://mcp.neon.tech/mcp",
        true,
        Some("https://console.neon.tech/app/settings/api-keys"),
    ),
    ready(
        "stripe",
        "Payments, customers and Stripe's documentation; needs a key",
        "https://mcp.stripe.com",
        true,
        Some("https://dashboard.stripe.com/apikeys"),
    ),
    ready(
        "tavily",
        "Web search and page reading; needs a key",
        "https://mcp.tavily.com/mcp",
        true,
        Some("https://app.tavily.com/home"),
    ),
    ready(
        "linear",
        "Your issues and projects in Linear; needs a key",
        "https://mcp.linear.app/mcp",
        true,
        Some("https://linear.app/settings/account/security"),
    ),
    ready(
        "memory",
        "Remembers facts between conversations; needs Node.js",
        "npx -y @modelcontextprotocol/server-memory",
        false,
        None,
    ),
    ready(
        "thinking",
        "Works through hard problems step by step; needs Node.js",
        "npx -y @modelcontextprotocol/server-sequential-thinking",
        false,
        None,
    ),
];
