//! `cargo xtask site`: the site a person reads, made from `docs/`, the catalog and the settings.

use cairn_core::catalog::{self, ACTIONS, Action, ArgKind};
use cairn_core::input::filter;
use cairn_core::model::settings::KEYS;
use cairn_text::{Lang, message_in};
use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, html};
use std::fmt::Write as _;
use std::path::Path;

const HOME: &str = include_str!("../site/home.html");
const PAGE: &str = include_str!("../site/page.html");
const CSS: &str = include_str!("../site/site.css");

/// Writes the site into `out`, its footer naming `version`.
pub fn make(out: &Path, version: &str) -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let version = version.trim_start_matches('v');
    std::fs::create_dir_all(out)?;
    let mut guides = Vec::new();
    for entry in std::fs::read_dir(root.join("docs"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "md") {
            let text = std::fs::read_to_string(&path)?;
            let slug = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            guides.push((slug, title(&text), text));
        }
    }
    guides.sort_by_key(|(slug, title, _)| (slug != "usage", title.clone()));
    let reference = [
        ("commands".to_string(), "Commands and tools".to_string()),
        ("keys".to_string(), "Configuration keys".to_string()),
    ];
    let side = |here: &str| {
        let mut s = String::from("<b>Guides</b>");
        let links = guides.iter().map(|(g, t, _)| (g, t));
        for (i, (slug, title)) in links
            .chain(reference.iter().map(|(g, t)| (g, t)))
            .enumerate()
        {
            if i == guides.len() {
                s.push_str("<b>Reference</b>");
            }
            let class = if slug == here { " class=\"here\"" } else { "" };
            let _ = write!(s, "<a href=\"{slug}.html\"{class}>{}</a>", esc(title));
        }
        s
    };
    let page = |slug: &str, title: &str, body: &str| {
        PAGE.replace("{title}", &esc(title))
            .replace("{side}", &side(slug))
            .replace("{version}", version)
            .replace("{body}", body)
    };
    for (slug, title, text) in &guides {
        std::fs::write(
            out.join(format!("{slug}.html")),
            page(slug, title, &markdown(text)),
        )?;
    }
    let (slug, title) = &reference[0];
    std::fs::write(
        out.join("commands.html"),
        page(slug, title, &commands(title)),
    )?;
    let (slug, title) = &reference[1];
    std::fs::write(out.join("keys.html"), page(slug, title, &keys(title)))?;
    std::fs::write(out.join("index.html"), HOME.replace("{version}", version))?;
    std::fs::write(out.join("site.css"), CSS)?;
    std::fs::copy(root.join("assets/logo/cairn.svg"), out.join("logo.svg"))?;
    for shot in std::fs::read_dir(root.join("assets/site"))? {
        let shot = shot?;
        std::fs::copy(shot.path(), out.join(shot.file_name()))?;
    }
    Ok(())
}

fn title(text: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix("# "))
        .unwrap_or_default()
        .to_string()
}

fn markdown(text: &str) -> String {
    let events =
        Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).map(|e| {
            match e {
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    id,
                }) => {
                    let dest_url = match dest_url.split_once(".md") {
                        Some((page, rest)) if !dest_url.contains("://") => {
                            CowStr::from(format!("{page}.html{rest}"))
                        }
                        _ => dest_url,
                    };
                    Event::Start(Tag::Link {
                        link_type,
                        dest_url,
                        title,
                        id,
                    })
                }
                Event::Start(Tag::Image {
                    link_type,
                    dest_url,
                    title,
                    id,
                }) => Event::Start(Tag::Image {
                    link_type,
                    dest_url: match dest_url.strip_prefix("../assets/site/") {
                        Some(file) => CowStr::from(file.to_string()),
                        None => dest_url,
                    },
                    title,
                    id,
                }),
                e => e,
            }
        });
    let mut body = String::new();
    html::push_html(&mut body, events);
    body
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn words(id: &str) -> String {
    esc(&message_in(Lang::En, id, &[]).unwrap_or_default())
}

fn commands(title: &str) -> String {
    let mut s = format!(
        "<h1>{title}</h1><p>Each command is an MCP tool of the same name: <code>cairn task new</code> is <code>task_new</code>.</p>"
    );
    for a in ACTIONS {
        command(&mut s, a);
    }
    s
}

fn command(s: &mut String, a: &Action) {
    let id = a.name.replace('.', "-");
    let _ = write!(
        s,
        "<h2 id=\"{id}\"><code>cairn {}</code></h2><p><code>{}</code> · {}</p><p>{}</p>",
        a.line(),
        a.tool(),
        words(&format!("{id}-short")),
        words(&format!("{id}-does"))
    );
    if !a.args.is_empty() {
        s.push_str("<ul class=\"cmd-args\">");
        for arg in a.offered() {
            let name = match (arg.positional, arg.kind) {
                (true, _) | (_, ArgKind::Secret) => format!("&lt;{}&gt;", arg.name),
                (false, ArgKind::Bool) => format!("--{}", arg.name),
                _ => format!("--{} &lt;{}&gt;", arg.name, arg.name),
            };
            let mut said = words(&format!("{id}--{}", arg.name));
            if !arg.one_of.is_empty() {
                let _ = write!(said, " ({})", arg.one_of.join(", "));
            }
            if arg.required {
                said.push_str(" <em>required</em>");
            }
            if arg.name == "filter" {
                said.push_str("<ul>");
                for k in catalog::filter_keys(a.name) {
                    let _ = write!(
                        said,
                        "<li><code>{}</code> {}</li>",
                        filter::said(k),
                        words(&format!("{id}--{k}"))
                    );
                }
                said.push_str("</ul>");
            }
            let _ = write!(s, "<li><code>{name}</code> {said}</li>");
        }
        s.push_str("</ul>");
    }
    let examples = words(&format!("{id}-example"));
    if !examples.is_empty() {
        let _ = write!(s, "<pre><code>{examples}</code></pre>");
    }
}

fn keys(title: &str) -> String {
    let mut s = format!(
        "<h1>{title}</h1><p><code>cairn config set &lt;key&gt; &lt;value&gt;</code> sets one; <code>cairn config show</code> says each one in force. See <a href=\"config.html\">Settings and workspaces</a>.</p><table><thead><tr><th>key</th><th>takes</th><th>default</th><th>levels</th></tr></thead><tbody>"
    );
    for k in KEYS {
        let takes = match k.choices() {
            [] => k.kind().to_string(),
            c => c.join(", "),
        };
        let levels: Vec<_> = k.levels.iter().map(|l| l.as_str()).collect();
        let _ = write!(
            s,
            "<tr><td><code>{}</code></td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>",
            k.name,
            esc(&takes),
            esc(k.default),
            levels.join(", ")
        );
    }
    s.push_str("</tbody></table>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guide_s_links_and_pictures_point_inside_the_site() {
        let got = markdown("[d](devices.md#keys) ![n](../assets/site/how-node.svg)");
        assert!(got.contains("href=\"devices.html#keys\""), "{got}");
        assert!(got.contains("src=\"how-node.svg\""), "{got}");
    }
}
