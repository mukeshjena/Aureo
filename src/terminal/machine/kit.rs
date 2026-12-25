//! Python modules of the app's own, which commands can import: `aureosheet` makes good looking
//! Excel files, `aureodeck` PowerPoint files, and `aureodoc` PDFs with fonts it brings along.

macro_rules! kit {
    ($($name:literal),* ; $($other:literal = $file:literal),* $(,)?) => {
        &[
            $(($name, include_bytes!(concat!("../../../assets/python/", $name)) as &[u8]),)*
            $(($other, include_bytes!(concat!("../../../assets/", $file)) as &[u8]),)*
        ]
    };
}

/// Every file with its place below the folder of the modules.
pub const KIT: &[(&str, &[u8])] = kit![
    "aureoease.py",
    "aureosheet.py",
    "aureosheet_more.py",
    "aureoword.py",
    "aureoword_parts.py",
    "aureodeck.py",
    "aureodeck_looks.py",
    "aureochart.py",
    "aureosite.py",
    "aureosite_css.py",
    "aureosite_page.py",
    "aureodoc.py",
    "aureodoc.css",
    "aureodoc_parts.py",
    "aureodoc_looks.css",
    "fonts/AureoSans-400.ttf",
    "fonts/AureoSans-600.ttf",
    "fonts/AureoSerif-400.ttf",
    "fonts/AureoSerif-600.ttf",
    "fonts/AureoSansItalic-400.ttf",
    "fonts/AureoSerifItalic-400.ttf",
    "fonts/AureoGrotesk-700.ttf",
    "fonts/AureoDisplay-400.ttf",
    "fonts/AureoMono-400.ttf",
    "fonts/LICENSE.txt";
    // The drawn signs of the design kit, for slides too.
    "icons.json" = "kit/icons.json",
    "ICONS-LICENSE.txt" = "kit/ICONS-LICENSE.txt",
];

/// Writes them into `dir`; files that are there already stay as they are when they are the same.
#[cfg(not(target_os = "android"))]
pub fn write(dir: &std::path::Path) -> std::io::Result<()> {
    for (name, bytes) in KIT {
        let file = dir.join(name);
        if std::fs::read(&file).is_ok_and(|was| was == *bytes) {
            continue;
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(file, bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modules_are_written_with_their_fonts() {
        let dir = std::env::temp_dir().join(format!("aureo-kit-{}", uuid::Uuid::new_v4()));
        write(&dir).expect("write");
        std::fs::write(dir.join("aureodoc.css"), "old").expect("old");
        write(&dir).expect("again");
        for (name, bytes) in KIT {
            assert_eq!(std::fs::read(dir.join(name)).expect(name), *bytes);
        }
        // Every font the module names is there.
        let module = std::fs::read_to_string(dir.join("aureodoc.py")).expect("module");
        for (name, _) in KIT.iter().filter(|(n, _)| n.ends_with(".ttf")) {
            let (family, weight) = name["fonts/".len()..name.len() - 4]
                .split_once('-')
                .expect("name");
            assert!(module.contains(&format!("(\"{family}\", {weight})")));
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// A module that is left out here would be missing only on the phone.
    #[test]
    fn what_a_module_imports_comes_along() {
        for (name, bytes) in KIT.iter().filter(|(n, _)| n.ends_with(".py")) {
            let text = std::str::from_utf8(bytes).expect("text");
            let words = text.lines().filter_map(|l| {
                let l = l.trim_start();
                l.strip_prefix("from ")
                    .or_else(|| l.strip_prefix("import "))
            });
            for module in words.filter_map(|l| l.split([' ', ',', '.']).next()) {
                let file = format!("{module}.py");
                let ours = module.starts_with("aureo");
                assert!(
                    !ours || KIT.iter().any(|(n, _)| *n == file),
                    "{name}: {file}"
                );
            }
        }
    }
}
