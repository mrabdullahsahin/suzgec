//! Elle yazılmış özyinelemeli inişli ayrıştırıcı.

use super::date::{parse_range, Range};
use crate::{
    error::{Error, Result},
    model::Id,
};
use chrono::Local;

const MAX_LEN: usize = 8_000;
const MAX_DEPTH: usize = 40;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Not(Box<Expr>),
    Term(Term),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Term {
    Text(TextField, Pattern),
    Tag(Pattern),
    Label(Vec<Pattern>),
    LabelId(Vec<Id>),
    Feed(Vec<Id>),
    Category(Vec<Id>),
    Entry(Vec<Id>),
    Date(DateField, Range),
    Saved(Vec<String>),
    Is(State),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    Any,
    Title,
    Author,
    Body,
    Url,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateField {
    Discovered,
    Published,
    Modified,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Read,
    Unread,
    Starred,
    Video,
    Audio,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Word(String),
    Phrase(String),
    /// `(?im)` bayrakları desene gömülü, derlenebildiği doğrulanmış ifade.
    Regex(String),
}

/// Boş sorgu her şeyle eşleşir ve `None` döner.
pub fn parse(input: &str) -> Result<Option<Expr>> {
    if input.len() > MAX_LEN {
        return Err(Error::Query { pos: MAX_LEN, message: "queryTooLong".into() });
    }
    let mut p = Parser { src: input.chars().collect(), pos: 0, depth: 0 };
    p.ws();
    if p.eof() {
        return Ok(None);
    }
    let e = p.or_expr()?;
    p.ws();
    if !p.eof() {
        return p.err("unexpectedParen");
    }
    Ok(Some(e))
}

struct Parser {
    src: Vec<char>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }
    fn peek(&self) -> Option<char> {
        self.src.get(self.pos).copied()
    }
    fn at(&self, i: usize) -> Option<char> {
        self.src.get(self.pos + i).copied()
    }
    fn ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
    }
    fn err<T>(&self, message: &str) -> Result<T> {
        Err(Error::Query { pos: self.pos, message: message.into() })
    }

    /// Kelimenin tamamı `kw` ise tüketir.
    fn keyword(&mut self, kw: &str) -> bool {
        let n = kw.chars().count();
        let hit = kw.chars().enumerate().all(|(i, c)| self.at(i) == Some(c))
            && self.at(n).is_none_or(|c| c.is_whitespace() || c == '(' || c == ')');
        if hit {
            self.pos += n;
        }
        hit
    }

    fn or_expr(&mut self) -> Result<Expr> {
        let mut parts = vec![self.and_expr()?];
        loop {
            self.ws();
            if !self.keyword("OR") {
                break;
            }
            self.ws();
            // Yazarken "a OR " ara halinde hata göstermek yerine sondaki OR'u yok say.
            if self.eof() {
                break;
            }
            parts.push(self.and_expr()?);
        }
        Ok(if parts.len() == 1 { parts.remove(0) } else { Expr::Or(parts) })
    }

    fn and_expr(&mut self) -> Result<Expr> {
        let mut parts = Vec::new();
        loop {
            self.ws();
            if self.eof() || self.peek() == Some(')') {
                break;
            }
            let save = self.pos;
            if self.keyword("OR") {
                self.pos = save;
                break;
            }
            if self.keyword("AND") {
                continue;
            }
            parts.push(self.unary()?);
        }
        match parts.len() {
            0 => self.err("missingTerm"),
            1 => Ok(parts.remove(0)),
            _ => Ok(Expr::And(parts)),
        }
    }

    fn unary(&mut self) -> Result<Expr> {
        if matches!(self.peek(), Some('!' | '-')) && self.at(1).is_some_and(|c| !c.is_whitespace() && c != ')') {
            self.pos += 1;
            // "--x" ya da "!!x" çift olumsuzlama değil, düz metindir.
            if matches!(self.peek(), Some('!' | '-')) {
                self.pos -= 1;
                return self.term();
            }
            return Ok(Expr::Not(Box::new(self.primary()?)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr> {
        if self.peek() != Some('(') {
            return self.term();
        }
        let open = self.pos;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.err("tooDeep");
        }
        self.pos += 1;
        let e = self.or_expr()?;
        self.ws();
        if self.peek() != Some(')') {
            return Err(Error::Query { pos: open, message: "unclosedParen".into() });
        }
        self.pos += 1;
        self.depth -= 1;
        Ok(e)
    }

    fn term(&mut self) -> Result<Expr> {
        let start = self.pos;
        if self.peek() == Some('#') && self.at(1).is_some_and(|c| !c.is_whitespace()) {
            self.pos += 1;
            return Ok(Expr::Term(Term::Tag(self.pattern()?)));
        }
        if let Some(op) = self.operator() {
            let term = self.operand(&op, start)?;
            return Ok(Expr::Term(term));
        }
        Ok(Expr::Term(Term::Text(TextField::Any, self.pattern()?)))
    }

    /// `ad:` biçiminde bilinen bir işleç varsa ve ardından değer geliyorsa tüketir.
    fn operator(&mut self) -> Option<String> {
        const OPS: &[&str] = &[
            "f", "c", "e", "L", "S", "author", "intitle", "intext", "inurl", "date", "pubdate", "mdate", "userdate",
            "label", "labels", "search", "is",
        ];
        let colon = self.src[self.pos..].iter().take(12).position(|c| *c == ':')?;
        let name: String = self.src[self.pos..self.pos + colon].iter().collect();
        let next = self.at(colon + 1)?;
        if !OPS.contains(&name.as_str()) || next.is_whitespace() || next == ')' {
            return None;
        }
        self.pos += colon + 1;
        Some(name)
    }

    fn operand(&mut self, op: &str, start: usize) -> Result<Term> {
        Ok(match op {
            "intitle" => Term::Text(TextField::Title, self.pattern()?),
            "author" => Term::Text(TextField::Author, self.pattern()?),
            "intext" => Term::Text(TextField::Body, self.pattern()?),
            "inurl" => Term::Text(TextField::Url, self.pattern()?),
            "label" => Term::Label(vec![self.pattern()?]),
            "labels" => Term::Label(
                self.literal()?.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| Pattern::Phrase(s.into())).collect(),
            ),
            "f" => Term::Feed(self.ids()?),
            "c" => Term::Category(self.ids()?),
            "e" => Term::Entry(self.ids()?),
            "L" => Term::LabelId(self.ids()?),
            "search" => Term::Saved(vec![self.literal()?]),
            "S" => Term::Saved(self.ids()?.into_iter().map(|i| i.to_string()).collect()),
            "is" => match self.literal()?.to_lowercase().as_str() {
                "read" => Term::Is(State::Read),
                "unread" => Term::Is(State::Unread),
                "starred" | "favorite" => Term::Is(State::Starred),
                "video" => Term::Is(State::Video),
                "audio" | "podcast" => Term::Is(State::Audio),
                _ => return Err(Error::Query { pos: start, message: "unknownState".into() }),
            },
            _ => {
                let field = match op {
                    "date" => DateField::Discovered,
                    "pubdate" => DateField::Published,
                    "mdate" => DateField::Modified,
                    _ => DateField::User,
                };
                let raw = self.literal()?;
                match parse_range(&raw, Local::now()) {
                    Some(r) => Term::Date(field, r),
                    None => return Err(Error::Query { pos: start, message: "invalidDate".into() }),
                }
            }
        })
    }

    fn ids(&mut self) -> Result<Vec<Id>> {
        let start = self.pos;
        self.literal()?
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| s.trim().parse::<Id>())
            .collect::<std::result::Result<Vec<_>, _>>()
            .ok()
            .filter(|v| !v.is_empty())
            .ok_or(Error::Query { pos: start, message: "invalidId".into() })
    }

    /// Tırnaklı ya da tırnaksız değer; düzenli ifade kabul etmez.
    fn literal(&mut self) -> Result<String> {
        Ok(match self.quoted() {
            Some(s) => s,
            None => self.word(),
        })
    }

    fn pattern(&mut self) -> Result<Pattern> {
        if let Some(s) = self.quoted() {
            return Ok(Pattern::Phrase(s));
        }
        if let Some(re) = self.regex()? {
            return Ok(re);
        }
        Ok(Pattern::Word(self.word()))
    }

    fn quoted(&mut self) -> Option<String> {
        let q = self.peek().filter(|c| matches!(c, '"' | '\''))?;
        // Kapanmayan tek tırnak kesme işaretidir ('90lar), dize değil.
        let end = self.src[self.pos + 1..].iter().position(|c| *c == q);
        let end = match (end, q) {
            (Some(e), _) => self.pos + 1 + e,
            (None, '"') => self.src.len(),
            (None, _) => return None,
        };
        let s: String = self.src[self.pos + 1..end].iter().collect();
        self.pos = (end + 1).min(self.src.len());
        Some(s)
    }

    fn regex(&mut self) -> Result<Option<Pattern>> {
        if self.peek() != Some('/') {
            return Ok(None);
        }
        let mut i = self.pos + 1;
        while let Some(c) = self.src.get(i) {
            match c {
                '\\' => i += 1,
                '/' => break,
                _ => {}
            }
            i += 1;
        }
        // Kapanış yoksa "/etc" gibi düz metindir.
        if i >= self.src.len() || i == self.pos + 1 {
            return Ok(None);
        }
        let mut end = i + 1;
        let mut flags = String::new();
        while let Some(c @ ('i' | 'm')) = self.src.get(end).copied() {
            if !flags.contains(c) {
                flags.push(c);
            }
            end += 1;
        }
        if self.src.get(end).is_some_and(|c| !c.is_whitespace() && *c != ')') {
            return Ok(None);
        }
        let body: String = self.src[self.pos + 1..i].iter().collect::<String>().replace("\\/", "/");
        let full = if flags.is_empty() { body } else { format!("(?{flags}){body}") };
        if regex::Regex::new(&full).is_err() {
            return self.err("invalidRegex");
        }
        self.pos = end;
        Ok(Some(Pattern::Regex(full)))
    }

    fn word(&mut self) -> String {
        let mut out = String::new();
        let mut open = 0usize;
        while let Some(c) = self.peek() {
            if c == '\\' && matches!(self.at(1), Some('(' | ')' | '\\' | '"')) {
                out.push(self.at(1).unwrap());
                self.pos += 2;
                continue;
            }
            match c {
                _ if c.is_whitespace() => break,
                '(' if out.is_empty() => break,
                '(' => open += 1,
                // "f(x)" kelimenin parçası, "(a b)" ise gruptur.
                ')' if open == 0 => break,
                ')' => open -= 1,
                _ => {}
            }
            out.push(c);
            self.pos += 1;
        }
        // En az bir karakter tüketmeden dönmek sonsuz döngü demektir.
        if out.is_empty() {
            if let Some(c) = self.peek().filter(|c| *c != ')' && !c.is_whitespace()) {
                out.push(c);
                self.pos += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Expr {
        Expr::Term(Term::Text(TextField::Any, Pattern::Word(s.into())))
    }
    fn p(s: &str) -> Expr {
        parse(s).unwrap_or_else(|e| panic!("{s}: {e}")).unwrap()
    }
    fn code(s: &str) -> String {
        match parse(s) {
            Err(Error::Query { message, .. }) => message,
            other => panic!("{s}: {other:?}"),
        }
    }

    #[test]
    fn precedence_and_negation() {
        assert_eq!(parse("  ").unwrap(), None);
        assert_eq!(p("a b"), Expr::And(vec![w("a"), w("b")]));
        assert_eq!(p("a b OR c"), Expr::Or(vec![Expr::And(vec![w("a"), w("b")]), w("c")]));
        assert_eq!(p("a (b OR c)"), Expr::And(vec![w("a"), Expr::Or(vec![w("b"), w("c")])]));
        assert_eq!(p("-a"), Expr::Not(Box::new(w("a"))));
        assert_eq!(p("!(a b)"), Expr::Not(Box::new(Expr::And(vec![w("a"), w("b")]))));
        assert_eq!(p("a AND b"), p("a b"));
        assert_eq!(p("ORman ANDaç"), Expr::And(vec![w("ORman"), w("ANDaç")]));
        assert_eq!(p("yarı-iletken - x"), Expr::And(vec![w("yarı-iletken"), w("-"), w("x")]));
        assert_eq!(p("a OR "), w("a"));
    }

    #[test]
    fn operators() {
        use TextField::*;
        let t = |f, p| Expr::Term(Term::Text(f, p));
        assert_eq!(p("intitle:rust"), t(Title, Pattern::Word("rust".into())));
        assert_eq!(p("author:\"Ada Lovelace\""), t(Author, Pattern::Phrase("Ada Lovelace".into())));
        assert_eq!(p("f:1,2"), Expr::Term(Term::Feed(vec![1, 2])));
        assert_eq!(p("#yapay"), Expr::Term(Term::Tag(Pattern::Word("yapay".into()))));
        assert_eq!(p("#'yapay zeka'"), Expr::Term(Term::Tag(Pattern::Phrase("yapay zeka".into()))));
        assert_eq!(p("labels:\"a, b\""), Expr::Term(Term::Label(vec![Pattern::Phrase("a".into()), Pattern::Phrase("b".into())])));
        assert_eq!(p("is:unread"), Expr::Term(Term::Is(State::Unread)));
        assert_eq!(p("search:sabah"), Expr::Term(Term::Saved(vec!["sabah".into()])));
        // Bilinmeyen işleç düz metindir; adres yapıştırmak hata vermemeli.
        assert_eq!(p("https://a.com/x"), w("https://a.com/x"));
        assert_eq!(p("intitle: x"), Expr::And(vec![w("intitle:"), w("x")]));
        assert_eq!(p("# x"), Expr::And(vec![w("#"), w("x")]));
        assert!(matches!(p("-date:P1W"), Expr::Not(_)));
    }

    #[test]
    fn regexes_quotes_and_escapes() {
        let any = |p| Expr::Term(Term::Text(TextField::Any, p));
        assert_eq!(p("/^Lo+l/i"), any(Pattern::Regex("(?i)^Lo+l".into())));
        assert_eq!(p(r"/a\/b c/"), any(Pattern::Regex("a/b c".into())));
        assert_eq!(p("/etc/hosts"), w("/etc/hosts"));
        assert_eq!(p("/usr"), w("/usr"));
        assert_eq!(p(r"\(x\)"), w("(x)"));
assert_eq!(p("f(x)y"), w("f(x)y"));
        assert_eq!(p("\"açık kalan"), any(Pattern::Phrase("açık kalan".into())));
        assert_eq!(p("'90lar"), w("'90lar"));
    }

    #[test]
    fn errors_carry_a_reason() {
        assert_eq!(code("(a"), "unclosedParen");
        assert_eq!(code("a )"), "unexpectedParen");
        assert_eq!(code("()"), "missingTerm");
        assert_eq!(code("OR"), "missingTerm");
        assert_eq!(code("f:abc"), "invalidId");
        assert_eq!(code("date:dün"), "invalidDate");
        assert_eq!(code("/(/"), "invalidRegex");
        assert_eq!(code("is:foo"), "unknownState");
        assert_eq!(code(&"(".repeat(5000)), "tooDeep");
        assert_eq!(code(&"a".repeat(9000)), "queryTooLong");
    }

    /// Hiçbir girdi ayrıştırıcıyı çökertmemeli ya da sonsuz döngüye sokmamalı.
    #[test]
    fn never_panics_on_random_input() {
        use rand::{rngs::StdRng, Rng, SeedableRng};
        const PIECES: &[&str] = &[
            "a", "ç", "(", ")", "\"", "'", "/", "\\", "-", "!", "#", ":", " ", "OR", "AND", "f:", "date:", "P1W", "intitle:",
            "label:", "is:", "1", ",", "i", "é", "🙂", "\n", "S:", "labels:",
        ];
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..40_000 {
            let s: String = (0..rng.random_range(0..14)).map(|_| PIECES[rng.random_range(0..PIECES.len())]).collect();
            let _ = parse(&s);
        }
    }
}
