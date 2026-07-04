use tracing::warn;

pub fn word_wrap(input_text: &str, max_width: usize) -> String {
    if max_width == 0 {
        warn!(input_text = input_text, "wrapping text with 0 max width");
        return input_text.to_string();
    }

    let mut out = String::with_capacity(input_text.len() + input_text.len() / max_width);
    let mut line_len = 0;
    let mut first_on_line = true;

    for word in input_text.split(' ') {
        if word.is_empty() {
            continue;
        }

        // Word exceeds max_width — flush current line, then chunk the word
        if word.len() > max_width {
            if line_len > 0 {
                out.push('\n');
            }
            line_len = 0;
            first_on_line = true;

            let mut chunk = word;
            while !chunk.is_empty() {
                if !first_on_line {
                    out.push('\n');
                }
                let take = chunk.char_indices()
                    .find(|&(i, _)| i >= max_width)
                    .map(|ic| ic.0)
                    .unwrap_or(chunk.len());
                out.push_str(&chunk[..take]);
                line_len = take;
                chunk = &chunk[take..];
                first_on_line = false;
            }
            continue;
        }

        // Fits on current line?
        let needed = if first_on_line { word.len() } else { word.len() + 1 };
        if line_len + needed <= max_width {
            if !first_on_line {
                out.push(' ');
            }
            out.push_str(word);
            line_len += needed;
            first_on_line = false;
        } else {
            // Flush line, start new one
            out.push('\n');
            out.push_str(word);
            line_len = word.len();
            first_on_line = false;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::word_wrap;

    #[test]
    fn empty_string() {
        assert_eq!(word_wrap("", 10), "");
    }

    #[test]
    fn text_shorter_than_width() {
        assert_eq!(word_wrap("hello world", 20), "hello world");
    }

    #[test]
    fn text_exactly_width() {
        assert_eq!(word_wrap("hello world", 11), "hello world");
    }

    #[test]
    fn wraps_at_word_boundary() {
        assert_eq!(
            word_wrap("hello world from rust", 11),
            "hello world\nfrom rust"
        );
    }

    #[test]
    fn wraps_multiple_times() {
        assert_eq!(
            word_wrap("one two three four five six", 8),
            "one two\nthree\nfour\nfive six"
        );
    }

    #[test]
    fn splits_long_word() {
        assert_eq!(
            word_wrap("supercalifragilistic", 5),
            "super\ncalif\nragil\nistic"
        );
    }
    #[test]
    fn splits_long_word_exact_chunks() {
        assert_eq!(
            word_wrap("abcdefghij", 2),
            "ab\ncd\nef\ngh\nij"
        );
    }

    #[test]
    fn splits_long_word_with_remainder() {
        assert_eq!(
            word_wrap("abcdefg", 3),
            "abc\ndef\ng"
        );
    }

    #[test]
    fn mixed_words_and_long_word() {
        assert_eq!(
            word_wrap("hello supercalifragilistic world", 5),
            "hello\nsuper\ncalif\nragil\nistic\nworld"
        );
    }

    #[test]
    fn width_one() {
        assert_eq!(
            word_wrap("abcd", 1),
            "a\nb\nc\nd"
        );
    }

    #[test]
    fn every_line_respects_max_width() {
        let wrapped = word_wrap(
            "the quick brown fox jumps over supercalifragilisticexpialidocious",
            10,
        );

        for line in wrapped.lines() {
            assert!(
                line.len() <= 10,
                "line exceeds width: {:?}",
                line
            );
        }
    }
}
