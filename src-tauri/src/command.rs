//! Turns a transcript that starts with the wake word into a command.

pub const WAKE_WORD: &str = "Jarvis";
/** Ways the recognizer may write the wake word, in lowercase. */
const HEARD_AS: [&str; 3] = ["jarvis", "jervis", "jarvus"];

const ORDINALS: [[&str; 2]; 8] = [
    ["first", "1st"],
    ["second", "2nd"],
    ["third", "3rd"],
    ["fourth", "4th"],
    ["fifth", "5th"],
    ["sixth", "6th"],
    ["seventh", "7th"],
    ["eighth", "8th"],
];

#[derive(Debug, PartialEq)]
pub enum Command {
    OpenApp(String),
    OpenUrl(String),
    /** 1 to 8 from the left; 9 is the last tab. */
    Tab(u8),
    NextScreen,
}

#[derive(Debug, PartialEq)]
pub enum Parsed {
    Dictation,
    Unknown,
    Run(Command),
}

/** @param text a transcript @return its words in lowercase, without surrounding punctuation */
fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-').to_lowercase())
        .filter(|w| !w.is_empty())
        .collect()
}

/** @param text a transcript @return true if it starts with the wake word */
pub fn is_command(text: &str) -> bool {
    words(text).first().is_some_and(|w| HEARD_AS.contains(&w.as_str()))
}

/** @param text a transcript @param apps installed app names @return what the transcript asks for */
pub fn parse(text: &str, apps: &[String]) -> Parsed {
    if !is_command(text) {
        return Parsed::Dictation;
    }
    let words = words(text);
    let words: Vec<&str> = words.iter().skip(1).map(String::as_str).collect();
    let mut target = match words.as_slice() {
        ["open" | "goto", rest @ ..] | ["go" | "switch", "to", rest @ ..] => rest,
        _ => return Parsed::Unknown,
    };
    if let ["the", rest @ ..] = target {
        target = rest;
    }
    command(target, apps).map_or(Parsed::Unknown, Parsed::Run)
}

/** @param target the words after the verb @param apps installed app names @return the command they name */
fn command(target: &[&str], apps: &[String]) -> Option<Command> {
    match target {
        [] => return None,
        ["next", "screen"] => return Some(Command::NextScreen),
        ["last", "tab"] => return Some(Command::Tab(9)),
        [n, "tab"] => {
            if let Some(i) = ORDINALS.iter().position(|o| o.contains(n)) {
                return Some(Command::Tab(i as u8 + 1));
            }
        }
        _ => {}
    }
    if let Some(app) = find_app(&target.join(" "), apps) {
        return Some(Command::OpenApp(app.clone()));
    }
    site(&target.concat()).or_else(|| address(&target.join(" "))).map(Command::OpenUrl)
}

/** @param spoken a name in lowercase @param apps installed app names @return the app it means */
fn find_app<'a>(spoken: &str, apps: &'a [String]) -> Option<&'a String> {
    let suffix = format!(" {spoken}");
    apps.iter().find(|a| a.to_lowercase() == spoken).or_else(|| {
        apps.iter()
            .filter(|a| {
                let name = a.to_lowercase();
                name.ends_with(&suffix) || name.split_once('.').is_some_and(|(stem, _)| stem == spoken)
            })
            .min_by_key(|a| a.len())
    })
}

/** @param name a site name @return its address, if it is one of the built-in sites */
fn site(name: &str) -> Option<String> {
    match name {
        "youtube" | "google" | "github" => Some(format!("https://{name}.com")),
        "gmail" => Some("https://mail.google.com".into()),
        _ => None,
    }
}

/** @param spoken words such as google dot com @return an https address, if they spell one */
fn address(spoken: &str) -> Option<String> {
    let text = spoken.replace(" dot ", ".");
    let host = text.split('/').next()?;
    let (_, tld) = host.rsplit_once('.')?;
    let allowed = |c: char| c.is_ascii_alphanumeric() || "-./".contains(c);
    let valid = text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text.chars().all(allowed)
        && tld.len() >= 2
        && tld.chars().all(|c| c.is_ascii_alphabetic());
    valid.then(|| format!("https://{text}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;

    fn run(text: &str) -> Parsed {
        let apps = ["Google Chrome", "Safari", "zoom.us", "Microsoft Teams"].map(String::from);
        parse(text, &apps)
    }

    #[test]
    fn only_a_leading_wake_word_makes_a_command() {
        assert_eq!(run("Open the door."), Parsed::Dictation);
        assert_eq!(run("Ask Jarvis to open Chrome."), Parsed::Dictation);
        assert_eq!(run(""), Parsed::Dictation);
        assert!(is_command("Jervis, open Chrome."));
        assert_eq!(run("Jarvis."), Parsed::Unknown);
        assert_eq!(run("Jarvis, open."), Parsed::Unknown);
        assert_eq!(run("Jarvis, make coffee."), Parsed::Unknown);
    }

    #[test]
    fn opens_apps_sites_and_addresses() {
        let chrome = Parsed::Run(OpenApp("Google Chrome".into()));
        assert_eq!(run("Jarvis, open Chrome."), chrome);
        assert_eq!(run("Jarvus switch to Google Chrome"), chrome);
        assert_eq!(run("Jarvis, open Zoom."), Parsed::Run(OpenApp("zoom.us".into())));
        assert_eq!(run("Jarvis, open YouTube."), Parsed::Run(OpenUrl("https://youtube.com".into())));
        assert_eq!(run("Jarvis, goto google.com."), Parsed::Run(OpenUrl("https://google.com".into())));
        assert_eq!(run("Jarvis, go to google dot com"), Parsed::Run(OpenUrl("https://google.com".into())));
    }

    #[test]
    fn switches_tabs_and_screens() {
        assert_eq!(run("Jarvis, switch to first tab."), Parsed::Run(Tab(1)));
        assert_eq!(run("Jarvis, switch to the 3rd tab"), Parsed::Run(Tab(3)));
        assert_eq!(run("Jarvis switch to last tab"), Parsed::Run(Tab(9)));
        assert_eq!(run("Jarvis, goto next screen."), Parsed::Run(NextScreen));
    }

    #[test]
    fn options_and_shell_text_are_not_targets() {
        assert_eq!(run("Jarvis open -n"), Parsed::Unknown);
        assert_eq!(run("Jarvis open a; rm x.com"), Parsed::Unknown);
    }
}
