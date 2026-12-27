//! `XML Checkpoint`: compares an XML document with a stored one, node by node.

use openguitest_formats::xmls::Options;
use roxmltree::{Document, Node};

/// Differences that are told at most.
const MOST: usize = 100;

/// What is not the same, each one with its place. As in TestComplete 15.86 (measured on 27/12/2026), only the spaces between the nodes do not count:
/// comments, instructions, the declaration of the document, the order of the attributes and whether a text is in a `CDATA` do.
pub fn differences(stored: &str, actual: &str, o: Options) -> Result<Vec<String>, String> {
    let read = |text: &str, what: &str| Document::parse_with_options(text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map(|_| ()).map_err(|e| format!("{what} is not a right XML: {e}"));
    read(stored, "the stored one")?;
    read(actual, "the other one")?;
    let options = || roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let (a, b) = (Document::parse_with_options(stored, options()).unwrap(), Document::parse_with_options(actual, options()).unwrap());
    let mut out = Vec::new();
    if !o.part {
        let declared = |t: &str| t.trim_start_matches('\u{feff}').trim_start().strip_prefix("<?xml ").and_then(|t| t.split_once("?>")).map(|(d, _)| d.split_whitespace().collect::<Vec<_>>().join(" "));
        let (x, y) = (declared(stored), declared(actual));
        if x != y {
            let said = |d: Option<String>| d.map_or("none".to_string(), |d| format!("<?xml {d}?>"));
            out.push(format!("/: the declaration is {} instead of {}", said(y), said(x)));
        }
        let around = |d: &Document| d.root().children().filter(|n| !n.is_element()).map(told).collect::<Vec<_>>();
        let (x, y) = (around(&a), around(&b));
        if x != y {
            out.push(format!("/: around the first element it has [{}] instead of [{}]", y.join(", "), x.join(", ")));
        }
    }
    let (a, b) = (a.root_element(), b.root_element());
    compare(a, b, o, &format!("/{}", name(a)), &mut out);
    // What is stored may begin further inside.
    if o.part && !out.is_empty() && b.descendants().skip(1).filter(|n| n.is_element()).any(|n| same(a, n, o)) {
        return Ok(vec![]);
    }
    Ok(out)
}

/// As it is written, with its prefix.
fn name(n: Node) -> String {
    let text = &n.document().input_text()[n.range()];
    text[1..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '>' | '/')).collect()
}

fn same_name(a: Node, b: Node, o: Options) -> bool {
    a.tag_name() == b.tag_name() && (o.no_prefixes || name(a) == name(b))
}

/// Attributes by their name, with their value, in their order.
fn attributes(n: Node, o: Options) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = Vec::new();
    if !o.no_attributes {
        all.extend(n.attributes().map(|a| {
            let written = &n.document().input_text()[a.range()];
            let own = written.split('=').next().unwrap_or("").trim_end();
            (if o.no_prefixes { a.namespace().map_or(a.name().into(), |s| format!("{{{s}}}{}", a.name())) } else { own.to_string() }, a.value().to_string())
        }));
    }
    if !o.no_declarations {
        // Only those that this node says, and not those that it has from above.
        let above = |p: Option<&str>| n.parent().filter(Node::is_element).and_then(|x| x.lookup_namespace_uri(p));
        all.extend(n.namespaces().filter(|s| s.name() != Some("xml") && above(s.name()) != Some(s.uri())).map(|s| (s.name().map_or("xmlns".into(), |p| format!("xmlns:{p}")), s.uri().to_string())));
    }
    all
}

/// All that there is, but the texts that are only spaces.
fn inside<'a, 'b>(n: Node<'a, 'b>) -> Vec<Node<'a, 'b>> {
    n.children().filter(|c| !c.is_text() || c.text().is_some_and(|t| !t.trim().is_empty())).collect()
}

fn same(a: Node, b: Node, o: Options) -> bool {
    let mut out = Vec::new();
    compare(a, b, o, "", &mut out);
    out.is_empty()
}

fn told(n: Node) -> String {
    let text = || short(n.text().unwrap_or(""));
    if let Some(p) = n.pi() {
        return format!("<?{} {}?>", p.target, short(p.value.unwrap_or("")));
    }
    if n.is_comment() {
        return format!("the comment '{}'", text());
    }
    if n.is_text() { format!("the {} '{}'", if marked(n) { "CDATA" } else { "text" }, text()) } else { format!("<{}>", name(n)) }
}

/// Whether a text is written inside of a `CDATA`.
fn marked(n: Node) -> bool {
    n.document().input_text()[n.range()].contains("<![CDATA[")
}

fn short(text: &str) -> String {
    let cut: String = text.chars().take(80).collect();
    if cut.len() < text.len() { cut + "…" } else { cut }
}

fn compare(a: Node, b: Node, o: Options, at: &str, out: &mut Vec<String>) {
    if out.len() >= MOST {
        return;
    }
    if !a.is_element() || !b.is_element() {
        let same = a.node_type() == b.node_type() && a.text() == b.text() && a.pi() == b.pi() && (!a.is_text() || marked(a) == marked(b));
        if !same {
            out.push(format!("{at}: it has {} instead of {}", told(b), told(a)));
        }
        return;
    }
    if !same_name(a, b, o) {
        out.push(format!("{at}: it is <{}> instead of <{}>", name(b), name(a)));
        return;
    }
    let (x, y) = (attributes(a, o), attributes(b, o));
    for (n, v) in &x {
        match y.iter().find(|(m, _)| m == n) {
            None => out.push(format!("{at}: the attribute {n} is missing")),
            Some((_, w)) if w != v => out.push(format!("{at}: the attribute {n} is '{}' instead of '{}'", short(w), short(v))),
            _ => {}
        }
    }
    if !o.part {
        out.extend(y.iter().filter(|(n, _)| !x.iter().any(|(m, _)| m == n)).map(|(n, _)| format!("{at}: the attribute {n} was not there")));
    }
    let order = |all: &[(String, String)]| all.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    let sorted = |mut all: Vec<String>| {
        all.sort();
        all
    };
    if !o.part && !o.any_order && order(&x) != order(&y) && sorted(order(&x)) == sorted(order(&y)) {
        out.push(format!("{at}: the attributes are in another order"));
    }
    let (x, y) = (inside(a), inside(b));
    let place = |all: &[Node], i: usize| {
        let n = all[i];
        if !n.is_element() {
            return at.to_string();
        }
        let twin = |m: &&Node| m.is_element() && name(**m) == name(n);
        if all.iter().filter(twin).count() > 1 { format!("{at}/{}[{}]", name(n), all[..i].iter().filter(twin).count() + 1) } else { format!("{at}/{}", name(n)) }
    };
    if o.any_order || o.part {
        let mut left: Vec<bool> = vec![true; y.len()];
        let mut from = 0;
        for (i, n) in x.iter().enumerate() {
            // The first one that is the same; in their order, after the one before.
            let start = if o.any_order { 0 } else { from };
            match (start..y.len()).find(|&j| left[j] && same(*n, y[j], o)) {
                Some(j) => (left[j], from) = (false, j + 1),
                None => {
                    // With only one like it, what it has is told.
                    let like: Vec<usize> = (start..y.len()).filter(|&j| left[j] && n.is_element() && y[j].is_element() && same_name(*n, y[j], o)).collect();
                    match like[..] {
                        [j] => {
                            (left[j], from) = (false, j + 1);
                            compare(*n, y[j], o, &place(&x, i), out);
                        }
                        _ => out.push(format!("{at}: {} is missing, as it is stored", told(*n))),
                    }
                }
            }
        }
        if !o.part {
            out.extend(y.iter().zip(left).filter(|(_, l)| *l).map(|(n, _)| format!("{at}: {} was not there", told(*n))));
        }
        return;
    }
    // One by one. When one is missing or new, the rest goes on after it.
    let alike = |a: Node, b: Node| a.node_type() == b.node_type() && (!a.is_element() || same_name(a, b, o));
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if alike(x[i], y[j]) {
            // One of several called the same, that is missing: those that come after are the same.
            if x.len() > y.len() && !same(x[i], y[j], o) && x[i + 1..].iter().take(x.len() - y.len()).any(|n| same(*n, y[j], o)) {
                out.push(format!("{at}: {} is missing", told(x[i])));
                i += 1;
                continue;
            }
            if y.len() > x.len() && !same(x[i], y[j], o) && y[j + 1..].iter().take(y.len() - x.len()).any(|n| same(x[i], *n, o)) {
                out.push(format!("{at}: {} was not there", told(y[j])));
                j += 1;
                continue;
            }
            compare(x[i], y[j], o, &place(&x, i), out);
            (i, j) = (i + 1, j + 1);
        } else if y[j + 1..].iter().any(|n| alike(x[i], *n)) && !x[i + 1..].iter().any(|n| alike(*n, y[j])) {
            out.push(format!("{at}: {} was not there", told(y[j])));
            j += 1;
        } else {
            out.push(format!("{at}: {} is missing", told(x[i])));
            i += 1;
        }
    }
    out.extend(x[i..].iter().map(|n| format!("{at}: {} is missing", told(*n))));
    out.extend(y[j..].iter().map(|n| format!("{at}: {} was not there", told(*n))));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_are_compared_node_by_node() {
        let of = |a: &str, b: &str, o: Options| differences(a, b, o).unwrap();
        let none = Options::default();
        assert!(of("<a><b x='1' y='2'>1</b>\r\n<c/></a>", "<a>\n  <b x=\"1\"  y=\"2\" >1</b>\n<c></c></a>", none).is_empty());
        assert_eq!(of("<a><b>1</b></a>", "<a><b>2</b></a>", none), ["/a/b: it has the text '2' instead of the text '1'"]);
        assert_eq!(of("<a><b/><b n='1'/></a>", "<a><b/><b n='2' m=''/></a>", none), ["/a/b[2]: the attribute n is '2' instead of '1'", "/a/b[2]: the attribute m was not there"]);
        assert_eq!(of("<a><b/><c/><d/></a>", "<a><b/><d/></a>", none), ["/a: <c> is missing"]);
        assert_eq!(of("<a><i>1</i><i>2</i><i>3</i></a>", "<a><i>1</i><i>3</i></a>", none), ["/a: <i> is missing"]);
        assert_eq!(of("<a><i>1</i></a>", "<a><i>0</i><i>1</i></a>", none), ["/a: <i> was not there"]);
        assert_eq!(of("<a/>", "<b/>", none), ["/a: it is <b> instead of <a>"]);
        // What TestComplete said that is not the same.
        for (a, b, said) in [
            ("<a x='1' y='2'/>", "<a y='2' x='1'/>", "/a: the attributes are in another order"), ("<a><b/></a>", "<a><!-- c --><b/></a>", "/a: the comment ' c ' was not there"),
            ("<a><b/></a>", "<a><?go now?><b/></a>", "/a: <?go now?> was not there"), ("<a>1</a>", "<a><![CDATA[1]]></a>", "/a: it has the CDATA '1' instead of the text '1'"),
            ("<a>1</a>", "<a> 1 </a>", "/a: it has the text ' 1 ' instead of the text '1'"), ("<a/>", "<?xml version=\"1.0\"?>\n<a/>", "/: the declaration is <?xml version=\"1.0\"?> instead of none"),
        ] {
            assert_eq!(of(a, b, none), [said]);
        }
        assert!(differences("<a/>", "<a>", none).unwrap_err().contains("the other one"));
    }

    #[test]
    fn what_is_left_out_does_not_count() {
        let same = |a: &str, b: &str, o: Options| {
            assert!(!differences(a, b, Options::default()).unwrap().is_empty(), "{a} {b}");
            differences(a, b, o).unwrap().is_empty()
        };
        let none = Options::default();
        assert!(same("<a><b/><c><d/><e/></c></a>", "<a><c><e/><d/></c><b/></a>", Options { any_order: true, ..none }));
        assert!(same("<a x='1'><b/></a>", "<a y='1'><b z=''/></a>", Options { no_attributes: true, ..none }));
        assert!(same("<a><b/></a>", "<a xmlns:p='u'><b/></a>", Options { no_declarations: true, ..none }));
        // The same names, called in another way.
        assert!(same("<p:a xmlns:p='u' p:x='1'/>", "<q:a xmlns:q='u' q:x='1'/>", Options { no_prefixes: true, no_declarations: true, ..none }));
        assert!(!differences("<p:a xmlns:p='u'/>", "<p:a xmlns:p='v'/>", Options { no_prefixes: true, no_declarations: true, ..none }).unwrap().is_empty());
        let part = Options { part: true, ..none };
        assert!(same("<a><b>1</b></a>", "<a when='now'><z/><b k=''>1</b><c/></a>", part));
        assert!(same("<b>1</b>", "<a><c><b>1</b></c></a>", part));
        assert_eq!(differences("<a><b>1</b><c/></a>", "<a><c/><b>1</b></a>", part).unwrap(), ["/a: <c> is missing, as it is stored"]);
        assert!(same("<a><b>1</b><c/></a>", "<a><c/><b>1</b><d/></a>", Options { any_order: true, ..part }));
    }
}
