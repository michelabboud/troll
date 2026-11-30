#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WizardTheme {
    pub color: bool,
    pub unicode: bool,
}

impl WizardTheme {
    pub fn new(color: bool, unicode: bool) -> Self {
        Self { color, unicode }
    }

    pub fn title(self, value: &str) -> String {
        self.style("1;36", value)
    }

    pub fn style(self, code: &str, value: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{value}\x1b[0m")
        } else {
            value.to_string()
        }
    }

    pub fn glyphs(self) -> WizardGlyphs {
        if self.unicode {
            WizardGlyphs {
                top_left: '╭',
                top_right: '╮',
                bottom_left: '╰',
                bottom_right: '╯',
                horizontal: '─',
                vertical: '│',
            }
        } else {
            WizardGlyphs {
                top_left: '+',
                top_right: '+',
                bottom_left: '+',
                bottom_right: '+',
                horizontal: '-',
                vertical: '|',
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WizardGlyphs {
    pub top_left: char,
    pub top_right: char,
    pub bottom_left: char,
    pub bottom_right: char,
    pub horizontal: char,
    pub vertical: char,
}

pub fn render_card(title: &str, body: &str, theme: WizardTheme, card_width: usize) -> String {
    let glyphs = theme.glyphs();
    let inner_width = card_width.saturating_sub(4);
    let mut output = String::new();
    output.push_str(&render_card_top(title, inner_width, &glyphs, theme));

    if body.trim().is_empty() {
        output.push_str(&render_card_line("", inner_width, glyphs.vertical));
    } else {
        for raw_line in body.lines() {
            if raw_line.trim().is_empty() {
                output.push_str(&render_card_line("", inner_width, glyphs.vertical));
                continue;
            }
            for line in wrap_card_line(raw_line, inner_width) {
                output.push_str(&render_card_line(&line, inner_width, glyphs.vertical));
            }
        }
    }

    output.push_str(&render_card_bottom(inner_width, &glyphs));
    output.push('\n');
    output
}

pub fn display_width(value: &str) -> usize {
    let mut width = 0;
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for escaped in chars.by_ref() {
                if ('@'..='~').contains(&escaped) {
                    break;
                }
            }
            continue;
        }
        width += 1;
    }
    width
}

fn render_card_top(
    title: &str,
    inner_width: usize,
    glyphs: &WizardGlyphs,
    theme: WizardTheme,
) -> String {
    let title = title.trim();
    let label = if title.is_empty() {
        String::new()
    } else {
        format!(" {title} ")
    };
    let label_width = display_width(&label);
    let label = if label.is_empty() {
        label
    } else {
        theme.title(&label)
    };
    let line_width = inner_width.saturating_add(1).saturating_sub(label_width);
    format!(
        "{}{}{}{}{}\n",
        glyphs.top_left,
        glyphs.horizontal,
        label,
        repeated(glyphs.horizontal, line_width),
        glyphs.top_right
    )
}

fn render_card_bottom(inner_width: usize, glyphs: &WizardGlyphs) -> String {
    format!(
        "{}{}{}\n",
        glyphs.bottom_left,
        repeated(glyphs.horizontal, inner_width + 2),
        glyphs.bottom_right
    )
}

fn render_card_line(line: &str, inner_width: usize, vertical: char) -> String {
    let padding = inner_width.saturating_sub(display_width(line));
    format!("{vertical} {line}{}{vertical}\n", " ".repeat(padding + 1))
}

fn wrap_card_line(line: &str, width: usize) -> Vec<String> {
    let trimmed = line.trim_end();
    if display_width(trimmed) <= width {
        return vec![trimmed.to_string()];
    }

    let mut lines = Vec::new();
    let mut current = String::new();

    for word in trimmed.split_whitespace() {
        let separator = if current.is_empty() { 0 } else { 1 };
        if display_width(&current) + separator + display_width(word) <= width {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
            continue;
        }

        if !current.is_empty() {
            lines.push(current);
            current = String::new();
        }

        if display_width(word) > width {
            lines.extend(chunk_long_word(word, width));
        } else {
            current.push_str(word);
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }

    if lines.is_empty() {
        vec![String::new()]
    } else {
        lines
    }
}

fn chunk_long_word(word: &str, width: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for ch in word.chars() {
        if display_width(&current) >= width {
            chunks.push(current);
            current = String::new();
        }
        current.push(ch);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn repeated(ch: char, count: usize) -> String {
    std::iter::repeat_n(ch, count).collect()
}
