//! Sorgu ağacını parametreli SQL koşuluna çevirir. Kullanıcı metni asla SQL'e gömülmez.

use super::parse::{parse, DateField, Expr, Pattern, State, Term, TextField};
use crate::{
    error::{Error, Result},
    text::{fold, tokens},
};
use rusqlite::types::Value;

/// Kayıtlı sorguyu adından ya da numarasından bulur.
pub type SavedLookup<'a> = &'a dyn Fn(&str) -> Result<Option<String>>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Compiled {
    /// `e` takma adlı `entries` tablosu üzerinde koşul; boş sorguda "1".
    pub sql: String,
    pub params: Vec<Value>,
}

pub fn compile(input: &str, saved: SavedLookup) -> Result<Compiled> {
    let mut c = Ctx { out: Compiled::default(), saved, stack: Vec::new(), terms: 0 };
    match parse(input)? {
        Some(e) => c.expr(&e)?,
        None => c.out.sql.push('1'),
    }
    Ok(c.out)
}

struct Ctx<'a> {
    out: Compiled,
    saved: SavedLookup<'a>,
    stack: Vec<String>,
    terms: usize,
}

/// Birbirine başvuran kayıtlı aramalar katlanarak büyüyebilir.
const MAX_TERMS: usize = 500;

impl Ctx<'_> {
    fn push(&mut self, sql: &str) {
        self.out.sql.push_str(sql);
    }
    fn bind(&mut self, v: impl Into<Value>) {
        self.out.params.push(v.into());
        self.out.sql.push('?');
    }

    fn expr(&mut self, e: &Expr) -> Result<()> {
        match e {
            Expr::And(v) => self.join(v, " AND "),
            Expr::Or(v) => self.join(v, " OR "),
            Expr::Not(x) => {
                self.push("NOT ");
                self.push("(");
                self.expr(x)?;
                self.push(")");
                Ok(())
            }
            Expr::Term(t) => self.term(t),
        }
    }

    fn join(&mut self, v: &[Expr], sep: &str) -> Result<()> {
        self.push("(");
        for (i, x) in v.iter().enumerate() {
            if i > 0 {
                self.push(sep);
            }
            self.expr(x)?;
        }
        self.push(")");
        Ok(())
    }

    fn ids(&mut self, head: &str, ids: &[i64], tail: &str) {
        self.push(head);
        for (i, id) in ids.iter().enumerate() {
            if i > 0 {
                self.push(",");
            }
            self.bind(*id);
        }
        self.push(tail);
    }

    fn term(&mut self, t: &Term) -> Result<()> {
        self.terms += 1;
        if self.terms > MAX_TERMS {
            return Err(Error::Query { pos: 0, message: "tooComplex".into() });
        }
        match t {
            Term::Text(f, p) => self.text(*f, p),
            Term::Tag(p) => {
                self.push("(EXISTS(SELECT 1 FROM json_each(e.categories) j WHERE ");
                self.name_match("j.value", p);
                self.push(") OR ");
                self.label(std::slice::from_ref(p));
                self.push(")");
            }
            Term::Label(p) => self.label(p),
            Term::LabelId(ids) => {
                self.ids("EXISTS(SELECT 1 FROM entry_labels el WHERE el.entry_id = e.id AND el.label_id IN (", ids, "))")
            }
            Term::Feed(ids) => self.ids("e.feed_id IN (", ids, ")"),
            Term::Category(ids) => self.ids("e.feed_id IN (SELECT id FROM feeds WHERE category_id IN (", ids, "))"),
            Term::Entry(ids) => self.ids("e.id IN (", ids, ")"),
            Term::Is(s) => self.push(match s {
                State::Read => "e.is_read = 1",
                State::Unread => "e.is_read = 0",
                State::Starred => "e.is_starred = 1",
                State::Video => "e.video_id IS NOT NULL",
                State::Audio => "coalesce(e.enclosure ->> '$.mime', '') LIKE 'audio/%'",
            }),
            Term::Date(f, r) => {
                let col = match f {
                    DateField::Discovered => "e.fetched_at",
                    DateField::Published => "e.published_at",
                    DateField::Modified => "e.updated_at",
                    DateField::User => "e.user_at",
                };
                // NULL (hiç dokunulmamış) olumsuzlamada da doğru davransın diye coalesce.
                self.push("coalesce(");
                if let Some(a) = r.from {
                    self.push(&format!("{col} >= "));
                    self.bind(a);
                }
                if let Some(b) = r.to {
                    if r.from.is_some() {
                        self.push(" AND ");
                    }
                    self.push(&format!("{col} < "));
                    self.bind(b);
                }
                self.push(", 0)");
            }
            Term::Saved(names) => {
                self.push("(");
                for (i, n) in names.iter().enumerate() {
                    if i > 0 {
                        self.push(" OR ");
                    }
                    self.saved(n)?;
                }
                self.push(")");
            }
        }
        Ok(())
    }

    fn saved(&mut self, name: &str) -> Result<()> {
        let key = fold(name);
        let q = (self.saved)(name)?.ok_or_else(|| Error::Query { pos: 0, message: "unknownSearch".into() })?;
        // Kendine başvuran kayıtlı sorgu sonsuz özyineleme olur. İçerik de karşılaştırılır
        // çünkü aynı sorguya hem adıyla hem numarasıyla ulaşılabilir.
        if self.stack.contains(&key) || self.stack.contains(&q) || self.stack.len() > 16 {
            return Err(Error::Query { pos: 0, message: "circularSearch".into() });
        }
        self.stack.extend([key, q.clone()]);
        match parse(&q)? {
            Some(e) => {
                self.push("(");
                self.expr(&e)?;
                self.push(")");
            }
            None => self.push("1"),
        }
        self.stack.truncate(self.stack.len() - 2);
        Ok(())
    }

    fn label(&mut self, p: &[Pattern]) {
        self.push("EXISTS(SELECT 1 FROM entry_labels el JOIN labels l ON l.id = el.label_id WHERE el.entry_id = e.id AND (");
        if p.is_empty() {
            self.push("0");
        }
        for (i, p) in p.iter().enumerate() {
            if i > 0 {
                self.push(" OR ");
            }
            self.name_match("l.name", p);
        }
        self.push("))");
    }

    fn name_match(&mut self, col: &str, p: &Pattern) {
        match p {
            Pattern::Regex(re) => {
                self.push(&format!("{col} REGEXP "));
                self.bind(re.clone());
            }
            Pattern::Word(s) | Pattern::Phrase(s) => {
                self.push(&format!("fold({col}) = "));
                self.bind(fold(s.trim()));
            }
        }
    }

    fn text(&mut self, field: TextField, p: &Pattern) {
        let cols: &[&str] = match field {
            TextField::Any => &["e.title", "e.author", "e.text"],
            TextField::Title => &["e.title"],
            TextField::Author => &["e.author"],
            TextField::Body => &["e.text"],
            TextField::Url => &["e.link"],
        };
        let raw = match p {
            Pattern::Regex(re) => {
                let re = re.clone();
                return self.any_col(cols, |c, s| {
                    s.push(&format!("{c} REGEXP "));
                    s.bind(re.clone());
                });
            }
            Pattern::Word(s) | Pattern::Phrase(s) => s,
        };
        let toks = tokens(raw);
        // Adresler ve "C++", "$" gibi kelimesiz aramalar tam metin dizininde bulunamaz.
        let symbolic = raw.chars().any(|c| !c.is_alphanumeric() && !c.is_whitespace()) && toks.iter().map(|t| t.chars().count()).sum::<usize>() < 2;
        if field == TextField::Url || toks.is_empty() || symbolic {
            let needle = fold(raw);
            if needle.trim().is_empty() {
                return self.push("1");
            }
            return self.any_col(cols, |c, s| {
                s.push(&format!("instr(fold({c}), "));
                s.bind(needle.clone());
                s.push(") > 0");
            });
        }
        let col = match field {
            TextField::Title => "title : ",
            TextField::Author => "author : ",
            TextField::Body => "body : ",
            _ => "",
        };
        // Tırnaksız kelime önek olarak aranır: "haber" -> "haberler" de bulunur.
        let star = if matches!(p, Pattern::Word(_)) { "*" } else { "" };
        self.push("e.id IN (SELECT rowid FROM entries_fts WHERE entries_fts MATCH ");
        self.bind(format!("{col}\"{}\"{star}", toks.join(" ")));
        self.push(")");
    }

    fn any_col(&mut self, cols: &[&str], mut f: impl FnMut(&str, &mut Self)) {
        self.push("(");
        for (i, c) in cols.iter().enumerate() {
            if i > 0 {
                self.push(" OR ");
            }
            f(c, self);
        }
        self.push(")");
    }
}
