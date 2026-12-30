//! Aşırı iç içe HTML'i, pahalı ayrıştırıcılara vermeden önce yakalar.
//!
//! HTML ayrıştırma açık etiket sayısıyla karesel yavaşlar ve ağacı özyinelemeyle gezen
//! kütüphaneler derin ağaçta yığını taşırıp süreci düşürür. Etiketleri elle saymak
//! `<div></x>` ya da yorum içindeki `</div>` ile kandırılabildiği için gerçek ağaç kurucusu,
//! düğüm içeriği tutmayan bir hedefle çalıştırılır ve sınır aşıldığı an bırakılır.

use html5ever::{
    interface::{ElementFlags, NodeOrText, QuirksMode},
    ns, parse_document, parse_fragment,
    tendril::{StrTendril, TendrilSink},
    tree_builder::{TreeBuilderOpts, TreeSink},
    Attribute, ExpandedName, LocalName, ParseOpts, QualName,
};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    rc::Rc,
};

/// Tarayıcıların da uyguladığı sınır; gerçek sayfalar bunun çok altındadır.
const LIMIT: usize = 512;
/// Sınır parça aralarında yoklanır; bir parça derinliği en çok birkaç yüz artırabilir.
const CHUNK: usize = 1024;
const NONE: usize = usize::MAX;

pub fn too_deep(html: &str) -> bool {
    let b = html.as_bytes();
    let tags = b.windows(2).filter(|w| w[0] == b'<' && w[1].is_ascii_alphabetic()).count();
    if tags <= LIMIT {
        return false;
    }
    // Kapatılmamış biçim etiketleri her paragrafta yeniden açılıp ağacı katlayabilir.
    let max_nodes = tags * 4 + 10_000;
    // Kullanan kütüphanelerin kimi belge kimi parça, kimi betik açık kimi kapalı ayrıştırır.
    [(false, false), (false, true), (true, false), (true, true)].into_iter().any(|(doc, scripting)| exceeds(html, doc, scripting, max_nodes))
}

fn exceeds(html: &str, doc: bool, scripting: bool, max_nodes: usize) -> bool {
    let opts = ParseOpts { tree_builder: TreeBuilderOpts { scripting_enabled: scripting, ..Default::default() }, ..Default::default() };
    let sink = Sink::default();
    let mut p = if doc {
        parse_document(sink, opts)
    } else {
        parse_fragment(sink, opts, QualName::new(None, ns!(html), LocalName::from("body")), Vec::new(), false)
    };
    let mut rest = html;
    while !rest.is_empty() {
        let head = crate::feed::truncate(rest, CHUNK);
        rest = &rest[head.len()..];
        p.process(StrTendril::from(head));
        let s = &p.tokenizer.sink.sink;
        if s.deep.get() || s.nodes.borrow().len() > max_nodes {
            return true;
        }
    }
    false
}

struct Elem {
    id: usize,
    name: QualName,
    annotation: bool,
}

struct Info {
    /// Ebeveynin çocuk kutusu. Kutu taşınınca bütün çocuklar tek adımda taşınmış olur.
    parent: usize,
    children: usize,
}

struct Sink {
    nodes: RefCell<Vec<Info>>,
    /// Kutunun sahibi olan düğüm.
    boxes: RefCell<Vec<usize>>,
    root: Rc<Elem>,
    deep: Cell<bool>,
}

impl Default for Sink {
    fn default() -> Self {
        let root = Rc::new(Elem { id: 0, name: QualName::new(None, ns!(), LocalName::from("")), annotation: false });
        Sink { nodes: RefCell::new(vec![Info { parent: NONE, children: 0 }]), boxes: RefCell::new(vec![0]), root, deep: Cell::new(false) }
    }
}

impl Sink {
    fn node(&self, name: QualName, annotation: bool) -> Rc<Elem> {
        let (mut nodes, mut boxes) = (self.nodes.borrow_mut(), self.boxes.borrow_mut());
        let id = nodes.len();
        nodes.push(Info { parent: NONE, children: boxes.len() });
        boxes.push(id);
        Rc::new(Elem { id, name, annotation })
    }

    fn put(&self, child: NodeOrText<Rc<Elem>>, parent_box: usize) {
        let NodeOrText::AppendNode(c) = child else { return };
        let mut nodes = self.nodes.borrow_mut();
        nodes[c.id].parent = parent_box;
        let boxes = self.boxes.borrow();
        let (mut at, mut depth) = (c.id, 0);
        while nodes[at].parent != NONE {
            at = boxes[nodes[at].parent];
            depth += 1;
            if depth > LIMIT {
                return self.deep.set(true);
            }
        }
    }
}

impl TreeSink for Sink {
    type Handle = Rc<Elem>;
    type Output = ();
    type ElemName<'a> = ExpandedName<'a>;

    fn finish(self) {}
    fn parse_error(&self, _: Cow<'static, str>) {}
    fn get_document(&self) -> Rc<Elem> {
        self.root.clone()
    }
    fn elem_name<'a>(&'a self, target: &'a Rc<Elem>) -> ExpandedName<'a> {
        target.name.expanded()
    }
    fn create_element(&self, name: QualName, _: Vec<Attribute>, flags: ElementFlags) -> Rc<Elem> {
        self.node(name, flags.mathml_annotation_xml_integration_point)
    }
    fn create_comment(&self, _: StrTendril) -> Rc<Elem> {
        self.node(self.root.name.clone(), false)
    }
    fn create_pi(&self, _: StrTendril, _: StrTendril) -> Rc<Elem> {
        self.node(self.root.name.clone(), false)
    }
    fn append(&self, parent: &Rc<Elem>, child: NodeOrText<Rc<Elem>>) {
        let b = self.nodes.borrow()[parent.id].children;
        self.put(child, b);
    }
    fn append_based_on_parent_node(&self, element: &Rc<Elem>, prev: &Rc<Elem>, child: NodeOrText<Rc<Elem>>) {
        if self.nodes.borrow()[element.id].parent == NONE {
            self.append(prev, child);
        } else {
            self.append_before_sibling(element, child);
        }
    }
    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}
    /// Şablon içeriği ayrı bir kök değil şablonun çocuğu sayılır; iç içe şablonlar da ölçülür.
    fn get_template_contents(&self, target: &Rc<Elem>) -> Rc<Elem> {
        target.clone()
    }
    fn same_node(&self, x: &Rc<Elem>, y: &Rc<Elem>) -> bool {
        x.id == y.id
    }
    fn set_quirks_mode(&self, _: QuirksMode) {}
    fn append_before_sibling(&self, sibling: &Rc<Elem>, child: NodeOrText<Rc<Elem>>) {
        let b = self.nodes.borrow()[sibling.id].parent;
        self.put(child, b);
    }
    fn add_attrs_if_missing(&self, _: &Rc<Elem>, _: Vec<Attribute>) {}
    fn remove_from_parent(&self, target: &Rc<Elem>) {
        self.nodes.borrow_mut()[target.id].parent = NONE;
    }
    fn reparent_children(&self, node: &Rc<Elem>, new_parent: &Rc<Elem>) {
        let (mut nodes, mut boxes) = (self.nodes.borrow_mut(), self.boxes.borrow_mut());
        let moved = nodes[node.id].children;
        boxes[moved] = new_parent.id;
        nodes[node.id].children = boxes.len();
        boxes.push(node.id);
    }
    fn is_mathml_annotation_xml_integration_point(&self, e: &Rc<Elem>) -> bool {
        e.annotation
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn catches_every_way_to_nest() {
        for unit in [
            "<div>", "<div></x>", "<div></span>", "<div><!--</div>-->", "<div title='</div>'>", "<div><script></div></script>", "<div><marquee></div>",
            "<b><div></b>", "<div/>", "<svg><g>", "<svg><foreignObject><div></svg>", "<table><tr><td><div></table x", "<span>", "<template>",
            "<div></html><!-- -->", "<noscript><div>", "<noscript><!--</noscript><div><div>-->", "<ul><li>", "<select></div></select><div>",
        ] {
            let s = unit.repeat(40_000);
            let t = Instant::now();
            assert!(too_deep(&s), "{unit}");
            assert!(t.elapsed() < Duration::from_secs(4), "{unit}: {:?}", t.elapsed());
        }
        let s = format!("<frameset>{}", "<div>".repeat(20_000));
        assert!(too_deep(&s), "frameset");
        let open: String = (0..400).map(|i| format!("<b id={i}>")).collect();
        assert!(too_deep(&("<p>".to_owned() + &open + &"<p>x".repeat(50_000))), "formatting explosion");
    }

    #[test]
    fn ordinary_pages_pass() {
        let sloppy = "<div class=a><p>bir <b>iki<br>üç<li><a href='#'>x</a><img src=a><td></div>".repeat(5_000);
        let svg = format!("<svg>{}</svg>", "<path d='M0 0'/>".repeat(5_000));
        for s in [sloppy, svg, "<p>".repeat(20_000), "<br>".repeat(50_000), "<table><div>".repeat(5_000), "a < b ".repeat(5_000), format!("<table>{}</table>", "<tr><td>x<td>y".repeat(5_000)), "<ul>".to_owned() + &"<li>x".repeat(9_000)] {
            assert!(!too_deep(&s), "{}", &s[..60]);
        }
    }
}
