use tracing::warn;

pub fn word_wrap(input_text: &str, max_width: usize) -> Vec<String> {
    if input_text.is_empty() {
        return Vec::new();
    }
    if max_width == 0 {
        warn!(input_text = input_text, "wrapping text with 0 max width");
        return vec![input_text.to_string()];
    }

    let (out, _, _) = input_text
        .split(' ')
        .filter(|w| !w.is_empty())
        .fold(
            (
                String::with_capacity(input_text.len() + input_text.len() / max_width),
                0usize,
                true,
            ),
            |(mut out, line_len, first_on_line), word| {
                if word.len() > max_width {
                    if line_len > 0 {
                        out.push('\n');
                    }
                    let mut chunk = word;
                    let mut is_first = true;
                    let mut last_take = 0;
                    while !chunk.is_empty() {
                        last_take = chunk
                            .char_indices()
                            .find(|&(i, _)| i >= max_width)
                            .map(|ic| ic.0)
                            .unwrap_or(chunk.len());
                        if !is_first {
                            out.push('\n');
                        }
                        out.push_str(&chunk[..last_take]);
                        chunk = &chunk[last_take..];
                        is_first = false;
                    }
                    return (out, last_take, false);
                }

                let needed = if first_on_line { word.len() } else { word.len() + 1 };
                if line_len + needed > max_width {
                    out.push('\n');
                    out.push_str(word);
                    return (out, word.len(), false);
                }
                if first_on_line {
                    out.push_str(word);
                    return (out, word.len(), false);
                }
                out.push(' ');
                out.push_str(word);
                (out, line_len + word.len() + 1, false)
            },
        );

    out.lines().map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::word_wrap;

    #[test]
    fn empty_string() {
        assert!(word_wrap("", 10).is_empty());
    }

    #[test]
    fn text_shorter_than_width() {
        assert_eq!(word_wrap("hello world", 20), vec!["hello world"]);
    }

    #[test]
    fn text_exactly_width() {
        assert_eq!(word_wrap("hello world", 11), vec!["hello world"]);
    }

    #[test]
    fn wraps_at_word_boundary() {
        assert_eq!(
            word_wrap("hello world from rust", 11),
            vec!["hello world", "from rust"]
        );
    }

    #[test]
    fn wraps_multiple_times() {
        assert_eq!(
            word_wrap("one two three four five six", 8),
            vec!["one two", "three", "four", "five six"]
        );
    }

    #[test]
    fn splits_long_word() {
        assert_eq!(
            word_wrap("supercalifragilistic", 5),
            vec!["super", "calif", "ragil", "istic"]
        );
    }
    #[test]
    fn splits_long_word_exact_chunks() {
        assert_eq!(
            word_wrap("abcdefghij", 2),
            vec!["ab", "cd", "ef", "gh", "ij"]
        );
    }

    #[test]
    fn splits_long_word_with_remainder() {
        assert_eq!(word_wrap("abcdefg", 3), vec!["abc", "def", "g"]);
    }

    #[test]
    fn mixed_words_and_long_word() {
        assert_eq!(
            word_wrap("hello supercalifragilistic world", 5),
            vec!["hello", "super", "calif", "ragil", "istic", "world"]
        );
    }

    #[test]
    fn width_one() {
        assert_eq!(word_wrap("abcd", 1), vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn every_line_respects_max_width() {
        let wrapped = word_wrap(
            "the quick brown fox jumps over supercalifragilisticexpialidocious",
            10,
        );

        for line in &wrapped {
            assert!(line.len() <= 10, "line exceeds width: {:?}", line);
        }
    }
}
