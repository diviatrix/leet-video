#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IrcMessage {
    pub tags: Vec<(String, String)>,
    pub nick: String,
    pub command: String,
    pub channel: String,
    pub text: String,
}

impl IrcMessage {
    pub fn tag(&self, key: &str) -> String {
        self.tags
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
}

fn unescape_tag(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some(':') => out.push(';'),
            Some('r') => out.push('\r'),
            Some('n') => out.push('\n'),
            Some('v') => out.push('\u{000b}'),
            Some('t') => out.push('\t'),
            Some('b') => out.push('\u{0008}'),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

pub fn parse_line(line: &str) -> Option<IrcMessage> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let mut rest = line;
    let mut tags = Vec::new();
    if let Some(after) = rest.strip_prefix('@') {
        let (raw, tail) = after.split_once(' ')?;
        for pair in raw.split(';') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            tags.push((k.to_string(), unescape_tag(v)));
        }
        rest = tail;
    }
    let mut nick = String::new();
    if let Some(after) = rest.strip_prefix(':') {
        let (prefix, tail) = after.split_once(' ')?;
        nick = prefix
            .split(['!', '@'])
            .next()
            .unwrap_or(prefix)
            .to_string();
        rest = tail;
    }
    let (command, params) = match rest.split_once(' ') {
        Some((c, p)) => (c, p),
        None => (rest, ""),
    };
    let mut channel = String::new();
    let mut text = String::new();
    if !params.is_empty() {
        if let Some(trailing) = params.strip_prefix(':') {
            text = trailing.to_string();
        } else if let Some((first, trailing)) = params.split_once(" :") {
            channel = first.trim().trim_start_matches('#').to_string();
            text = trailing.to_string();
        } else {
            channel = params.trim().trim_start_matches('#').to_string();
        }
    }
    Some(IrcMessage {
        tags,
        nick,
        command: command.to_string(),
        channel,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_privmsg_with_tags() {
        let line = "@color=#FF0000;display-name=Some\\sName;mod=0 :some!some@some.tmi.twitch.tv PRIVMSG #chan :hello world :)";
        let m = parse_line(line).unwrap();
        assert_eq!(m.command, "PRIVMSG");
        assert_eq!(m.nick, "some");
        assert_eq!(m.channel, "chan");
        assert_eq!(m.text, "hello world :)");
        assert_eq!(m.tag("display-name"), "Some Name");
        assert_eq!(m.tag("color"), "#FF0000");
    }

    #[test]
    fn parses_ping_and_simple_commands() {
        let m = parse_line("PING :tmi.twitch.tv").unwrap();
        assert_eq!(m.command, "PING");
        assert_eq!(m.text, "tmi.twitch.tv");
        let m = parse_line(":tmi.twitch.tv 001 nick :Welcome").unwrap();
        assert_eq!(m.command, "001");
        assert_eq!(m.nick, "tmi.twitch.tv");
        assert_eq!(m.text, "Welcome");
    }

    #[test]
    fn parses_empty_and_joined_forms() {
        assert!(parse_line("").is_none());
        assert!(parse_line("   ").is_none());
        let m = parse_line(":u!u@u.tmi.twitch.tv JOIN #chan").unwrap();
        assert_eq!(m.channel, "chan");
        assert!(m.text.is_empty());
    }
}
