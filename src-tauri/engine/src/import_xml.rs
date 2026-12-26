//! Small bounded XML tree shared by the offline patch readers. No external entity resolution.

use quick_xml::{Reader, events::Event};

pub(crate) const MAX_XML: usize = 16 * 1024 * 1024;

#[derive(Debug, Default)]
pub(crate) struct Node {
    pub name: String,
    pub text: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn attr(&self, name: &str) -> &str {
        self.attrs.iter().find(|(key, _)| key == name).map_or("", |(_, value)| value.trim())
    }
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|n| n.name == name)
    }
    pub fn value(&self, name: &str) -> &str {
        self.child(name).map_or("", |n| n.text.trim())
    }
    pub fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |n| n.name == name)
    }
}

pub(crate) fn read(bytes: &[u8]) -> Result<Node, String> {
    if bytes.len() > MAX_XML {
        return Err("The XML file is too large to import (limit 16 MB)".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "The XML file must use UTF-8 text")?;
    let mut reader = Reader::from_str(text.trim_start_matches('\u{feff}'));
    reader.config_mut().expand_empty_elements = true;
    let mut stack = vec![Node::default()];
    let mut nodes = 0;
    loop {
        let event = reader.read_event().map_err(|e| format!("The XML file is damaged: {e}"))?;
        match event {
            Event::Start(e) => {
                nodes += 1;
                if nodes > 200_000 || stack.len() >= 128 {
                    return Err("The XML file is too complicated to import".into());
                }
                let name = e.local_name().as_ref().to_owned();
                let attrs = e
                    .attributes()
                    .map(|a| {
                        let a = a.map_err(|e| e.to_string())?;
                        let key = a.key.local_name().as_ref().to_owned();
                        let value = quick_xml::escape::unescape(&a.value).map_err(|e| e.to_string())?.into_owned();
                        Ok((key, value))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                stack.push(Node { name, attrs, ..Node::default() });
            }
            Event::End(_) => {
                if stack.len() < 2 {
                    return Err("The XML file has an unexpected closing tag".into());
                }
                let node = stack.pop().unwrap();
                stack.last_mut().unwrap().children.push(node);
            }
            Event::Text(e) => stack.last_mut().unwrap().text.push_str(e.as_ref()),
            Event::CData(e) => stack.last_mut().unwrap().text.push_str(e.as_ref()),
            Event::GeneralRef(e) => {
                let name = e.as_ref();
                let escaped = format!("&{name};");
                let value = quick_xml::escape::unescape(&escaped)
                    .map_err(|_| "The XML file uses an unsupported text entity")?;
                stack.last_mut().unwrap().text.push_str(&value);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err("The XML file ended before its closing tags".into());
    }
    let mut document = stack.pop().unwrap();
    if document.children.len() != 1 || !document.text.trim().is_empty() {
        return Err("The XML file needs one root element".into());
    }
    Ok(document.children.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_unknown_elements_and_reads_text_without_external_entities() {
        let xml =
            read(b"<Root label=\"Front &amp; back\"><Unknown/><Name>A &amp; B &#49; <![CDATA[<C>]]></Name></Root>")
                .unwrap();
        assert_eq!(xml.attr("label"), "Front & back");
        assert_eq!(xml.value("Name"), "A & B 1 <C>");
        assert!(
            read(b"<!DOCTYPE Root [<!ENTITY external SYSTEM 'file:///not-read'>]><Root>&external;</Root>").is_err()
        );
        assert!(read(b"<Root/><Other/>").is_err());
        assert!(read(b"<Root><Child></Root>").is_err());
        assert!(read(b"<Root>").is_err());
    }
}
